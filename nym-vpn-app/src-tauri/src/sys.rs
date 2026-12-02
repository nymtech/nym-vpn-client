use nym_platform_metadata::SysInfo;
use serde::Serialize;
use std::{env, process::Command};
use tracing::{debug, error, info, warn};
use ts_rs::TS;

#[cfg(any(target_os = "linux", target_os = "openbsd"))]
use std::{fs, path::PathBuf};

#[cfg(any(target_os = "linux", target_os = "openbsd"))]
use crate::fs::path::APP_DATA_DIR;

#[derive(Debug, Clone, Serialize, TS, strum::AsRefStr)]
#[serde(rename_all = "kebab-case")]
#[ts(export, export_to = "tauri.ts")]
pub enum GpuType {
    #[strum(serialize = "NVIDIA")]
    Nvidia,
    #[strum(serialize = "AMD")]
    Amd,
    Intel,
    Unknown(Option<String>),
}

#[derive(Debug, Clone, Serialize, TS, strum::AsRefStr, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
#[ts(export, export_to = "tauri.ts")]
pub enum DisplayServer {
    X11,
    Wayland,
    Unknown(Option<String>),
}

fn get_display_server() -> Option<DisplayServer> {
    if !cfg!(any(target_os = "linux", target_os = "openbsd")) {
        return None;
    }

    let display_server = match env::var("XDG_SESSION_TYPE")
        .inspect_err(|e| warn!("XDG_SESSION_TYPE not set or not valid: {e}"))
        .map(|s| s.to_lowercase())
    {
        Ok(s) if s == "x11" => DisplayServer::X11,
        Ok(s) if s == "wayland" => DisplayServer::Wayland,
        Ok(s) => {
            warn!("unknown display server: {}", s);
            DisplayServer::Unknown(Some(s))
        }
        _ => DisplayServer::Unknown(None),
    };
    Some(display_server)
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "tauri.ts")]
pub struct OsInfo {
    /// long version
    pub version: String,
    pub kernel: String,
    pub arch: String,
    pub hash: String,
    // set on Linux only
    pub display_server: Option<DisplayServer>,
    pub gpu: Option<GpuType>,
}

impl OsInfo {
    pub fn new() -> Self {
        let system = SysInfo::new();
        let hash = system.hash_identifier();
        let kernel = sysinfo::System::kernel_version().unwrap_or_else(|| "unknown".to_string());
        Self {
            version: system.os_version,
            kernel,
            arch: system.arch,
            display_server: get_display_server(),
            gpu: gpu_info(),
            hash,
        }
    }

    #[cfg(any(target_os = "linux", target_os = "openbsd"))]
    pub fn linux_check(&self) {
        // with NVIDIA gpu, there is an upstream issue with webkit dmabuf renderer
        // see https://github.com/tauri-apps/tauri/issues/9304
        if matches!(self.gpu, Some(GpuType::Nvidia)) {
            info!("NVIDIA gpu detected, disabling webkit dmabuf renderer");
            unsafe {
                env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
            }
        }
        colrv1_font_workaround();
    }

    #[cfg(any(target_os = "linux", target_os = "openbsd"))]
    pub fn print_linux_info(&self) {
        if let Some(ds) = &self.display_server {
            info!("display server: {}", ds.as_ref());
        }
        if let Some(gpu) = &self.gpu {
            info!("gpu: {}", gpu.as_ref());
        }
    }
}

/// Linux only
fn gpu_info() -> Option<GpuType> {
    if !cfg!(any(target_os = "linux", target_os = "openbsd")) {
        return None;
    }

    let Ok(output) = Command::new("lspci").arg("-nn").output().inspect_err(|e| {
        error!("failed to run lspci: {}", e);
    }) else {
        return Some(GpuType::Unknown(None));
    };
    if !output.status.success() {
        error!("lspci failed: {}", String::from_utf8_lossy(&output.stderr));
        return Some(GpuType::Unknown(None));
    }
    let output = String::from_utf8_lossy(&output.stdout);
    let Some(info) = output
        .lines()
        .find(|line| line.to_lowercase().contains("vga compatible controller"))
    else {
        warn!("no VGA device found in lspci output");
        return Some(GpuType::Unknown(None));
    };
    debug!("GPU info: {}", info);
    if info.to_lowercase().contains("nvidia") {
        return Some(GpuType::Nvidia);
    } else if info.to_lowercase().contains("amd") || info.contains("radeon") {
        return Some(GpuType::Amd);
    } else if info.to_lowercase().contains("intel") {
        return Some(GpuType::Intel);
    }
    info!("unknown GPU type: {}", info);
    Some(GpuType::Unknown(Some(info.to_string())))
}

/// The fontconfig file written by [`colrv1_font_workaround`] inside the app data dir.
#[cfg(any(target_os = "linux", target_os = "openbsd"))]
const FONTCONFIG_FILE_NAME: &str = "fonts.conf";

/// Env var holding the base config chosen by [`colrv1_font_workaround`], so an
/// exec-style restart can recover it once `FONTCONFIG_FILE` already points at
/// the generated file.
#[cfg(any(target_os = "linux", target_os = "openbsd"))]
const FONTCONFIG_BASE_ENV: &str = "NYM_VPN_FONTCONFIG_BASE";

/// Linux only
///
/// WebKitGTK's bundled Skia aborts with an out-of-bounds vector access in
/// `colrv1_configure_skpaint` when it rasterizes a COLRv1-format color font —
/// e.g. Fedora's default emoji font `Noto-COLRv1.ttf` — which kills the
/// WebKitWebProcess and leaves the window blank. Point `FONTCONFIG_FILE` at a
/// generated config that keeps the effective system font configuration but
/// rejects COLRv1 font files; CBDT/COLRv0 color fonts are unaffected.
///
/// See e.g. https://github.com/Niko1221/Strata/issues/4533 for the same
/// failure in another WebKitGTK-based app.
#[cfg(any(target_os = "linux", target_os = "openbsd"))]
fn colrv1_font_workaround() {
    let Some(data_dir) = APP_DATA_DIR.as_deref() else {
        warn!("app data dir unavailable, cannot apply COLRv1 font workaround");
        return;
    };
    let conf_path = data_dir.join(FONTCONFIG_FILE_NAME);

    // Chain the effective base config so system and user fonts keep resolving.
    // If FONTCONFIG_FILE is already set (e.g. by an AppImage runtime), include
    // that file instead of the default — unless it already points back at our
    // generated config, e.g. after an exec-style restart; in that case recover
    // the base chosen at first launch from FONTCONFIG_BASE_ENV. Otherwise
    // include the relative default name: fontconfig resolves it via
    // FONTCONFIG_PATH and then the standard config dirs, so a user-supplied
    // default config keeps working. The generated file is not on that search
    // path, so the include cannot resolve to itself.
    let base = env::var_os("FONTCONFIG_FILE")
        .map(PathBuf::from)
        .filter(|path| *path != conf_path)
        .or_else(|| env::var_os(FONTCONFIG_BASE_ENV).map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(FONTCONFIG_FILE_NAME));

    let conf = format!(
        concat!(
            "<?xml version=\"1.0\"?>\n",
            "<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n",
            "<fontconfig>\n",
            "  <include ignore_missing=\"yes\">{base}</include>\n",
            "  <selectfont>\n",
            "    <rejectfont>\n",
            "      <glob>*COLRv1*</glob>\n",
            "    </rejectfont>\n",
            "  </selectfont>\n",
            "</fontconfig>\n"
        ),
        base = xml_escape(&base.display().to_string())
    );

    // Write via a sibling temp file + rename: a concurrent fontconfig reader
    // (e.g. a WebKit process of an already running instance) must never see a
    // truncated file and lose the COLRv1 rejection.
    let tmp_path = conf_path.with_extension("tmp");
    if let Err(e) = fs::write(&tmp_path, conf).and_then(|_| fs::rename(&tmp_path, &conf_path)) {
        error!("failed to write {}: {}", conf_path.display(), e);
        return;
    }
    info!(
        "excluding COLRv1 fonts from the app fontconfig via {}",
        conf_path.display()
    );
    unsafe {
        env::set_var(FONTCONFIG_BASE_ENV, &base);
        env::set_var("FONTCONFIG_FILE", &conf_path);
    }
}

#[cfg(any(target_os = "linux", target_os = "openbsd"))]
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

impl std::fmt::Display for OsInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} {}", self.version, self.kernel, self.arch)
    }
}

impl Default for GpuType {
    fn default() -> Self {
        GpuType::Unknown(None)
    }
}
