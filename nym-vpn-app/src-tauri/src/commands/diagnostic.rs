use nym_vpn_lib_types as lib;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use tokio::sync::watch;
use tracing::{error, info, instrument};

use crate::{
    commands::fs::export_logs_archive,
    error::BackendError,
    state::SharedAppState,
    vpnd::{
        client::VpndClient,
        diagnostic::{DiagnosticReport, DiagnosticRunParams},
    },
};

/// Id of the last diagnostic run the frontend cancelled
#[derive(Default)]
pub struct CancelledDiagnostic(watch::Sender<Option<String>>);

impl CancelledDiagnostic {
    fn cancel(&self, run_id: String) {
        self.0.send_replace(Some(run_id));
    }

    /// Resolves once `run_id` is cancelled, including when that happened before this call
    async fn cancelled(&self, run_id: &str) {
        let mut rx = self.0.subscribe();
        rx.wait_for(|id| id.as_deref() == Some(run_id)).await.ok();
    }
}

/// Returns `None` if the run was cancelled with `cancel_diagnostic`.
#[instrument(skip(vpnd, cancelled))]
#[tauri::command]
pub async fn run_diagnostic(
    vpnd: State<'_, VpndClient>,
    cancelled: State<'_, CancelledDiagnostic>,
    run_id: String,
    params: DiagnosticRunParams,
) -> Result<Option<DiagnosticReport>, BackendError> {
    // Dropping the request on cancel is what makes the daemon stop the run
    let report = tokio::select! {
        report = vpnd.run_diagnostic(params.into()) => report,
        _ = cancelled.cancelled(&run_id) => {
            info!("diagnostic cancelled");
            return Ok(None);
        }
    };
    let report = report.map_err(|e| {
        error!("failed to run diagnostic: {e}");
        BackendError::from(e)
    })?;
    Ok(Some(report.into()))
}

#[instrument(skip(cancelled))]
#[tauri::command]
pub fn cancel_diagnostic(cancelled: State<'_, CancelledDiagnostic>, run_id: String) {
    cancelled.cancel(run_id);
}

#[instrument(skip_all)]
#[tauri::command]
pub async fn share_diagnostic(
    app: AppHandle,
    report: DiagnosticReport,
) -> Result<(), BackendError> {
    let json = serde_json::to_string_pretty(&report).map_err(|e| {
        error!("failed to serialize diagnostic report: {e}");
        BackendError::internal(&format!("failed to serialize diagnostic report: {e}"), None)
    })?;

    let Some(file_path) = app
        .dialog()
        .file()
        .add_filter("JSON files", &["json"])
        .set_file_name("diagnostic-report.json")
        .blocking_save_file()
    else {
        info!("user cancelled save dialog");
        return Ok(());
    };

    let output_path = file_path
        .as_path()
        .ok_or_else(|| BackendError::internal("failed to get save path", None))?
        .to_path_buf();

    std::fs::write(output_path, json).map_err(|e| {
        error!("failed to write diagnostic report: {e}");
        BackendError::internal(&format!("failed to write diagnostic report: {e}"), None)
    })?;

    Ok(())
}

/// Runs the diagnostic tool and lets the user save the resulting report, along with
/// the app and vpnd logs, as a single zip archive.
///
/// Returns `true` if the archive was created successfully, `false` if the user
/// cancelled the save dialog.
#[instrument(skip_all)]
#[tauri::command]
pub async fn share_diagnostics_and_logs(
    app: AppHandle,
    app_state: State<'_, SharedAppState>,
    vpnd: State<'_, VpndClient>,
) -> Result<bool, BackendError> {
    let params = lib::DiagnosticRunParams {
        gateway: None,
        skip_dns: false,
        skip_http: false,
        skip_hybrid_transport: false,
    };
    let report = vpnd.run_diagnostic(params).await.map_err(|e| {
        error!("failed to run diagnostic: {e}");
        BackendError::from(e)
    })?;
    let report = DiagnosticReport::from(report);

    let json = serde_json::to_string_pretty(&report).map_err(|e| {
        error!("failed to serialize diagnostic report: {e}");
        BackendError::internal(&format!("failed to serialize diagnostic report: {e}"), None)
    })?;

    export_logs_archive(
        &app,
        &app_state,
        &vpnd,
        "nymvpn-diagnostics.zip",
        Some(("diagnostic-report.json".to_owned(), json.into_bytes())),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::FutureExt;

    #[test]
    fn cancel_only_stops_the_run_it_names() {
        let state = CancelledDiagnostic::default();
        assert!(state.cancelled("a").now_or_never().is_none());

        state.cancel("a".into());
        assert!(state.cancelled("a").now_or_never().is_some());
        assert!(state.cancelled("b").now_or_never().is_none());
    }
}
