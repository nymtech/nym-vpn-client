# nym-vpn-android

## Purpose

The `nym-vpn-android` domain is the build, packaging, code-quality, and UI-validation scaffolding for the NymVPN Android client. It comprises the Gradle settings and root build script that assemble the `app`, `core`, `connectivity`, `logcatter`, and `billing` modules, the `app` module's build script that defines build types, product flavors, signing, output naming, and generated `BuildConfig` fields, the R8/ProGuard keep rules that protect the UniFFI, JNA, and navigation boundaries through shrinking, the ktlint/detekt/editorconfig configuration enforced on every module, the version catalog pinning third-party dependencies, and the Maestro flows that exercise the `mock` flavor end to end. The Kotlin application sources live in sibling domains; this domain governs how they are built, checked, signed, and smoke-tested.

## Requirements

### Requirement: NYM-VPN-REQ-00136 — The project is assembled as a fixed set of Gradle modules with a locked dependency source policy
The build SHALL name the root project `NymVPN`, SHALL include exactly the modules `:app`, `:core`, `:logcatter`, `:connectivity`, and `:billing`, SHALL resolve dependencies only from `google()`, `mavenCentral()`, and `https://jitpack.io` with `RepositoriesMode.FAIL_ON_PROJECT_REPOS` so a module cannot add its own repository, and SHALL pin the wrapper to Gradle `9.7.1` while provisioning a Java 25 daemon toolchain through the foojay resolver and compiling the `app` module with a Java 21 toolchain and `JvmTarget` 21.

#### Scenario: NYM-VPN-SCE-00467 — A module declares its own repository
- **WHEN** a subproject's build script adds a `repositories {}` block
- **THEN** dependency resolution fails because `FAIL_ON_PROJECT_REPOS` is in effect

#### Scenario: NYM-VPN-SCE-00468 — A module attempts to depend on an unlisted repository
- **WHEN** a dependency exists only in a Maven repository other than Google, Maven Central, or JitPack
- **THEN** resolution fails; only those three repositories are consulted

#### Scenario: NYM-VPN-SCE-00469 — The wrapper is invoked on a fresh machine
- **WHEN** `./gradlew` or `gradlew.bat` is run without a cached distribution
- **THEN** it downloads `gradle-9.7.1-all.zip` from `services.gradle.org` with a 10 second network timeout and no retries, and resolves the daemon JDK using the version-25 toolchain URLs in `gradle/gradle-daemon-jvm.properties`

#### Scenario: NYM-VPN-SCE-00470 — Gradle configuration cache encounters a problem
- **WHEN** a build script does something incompatible with the configuration cache
- **THEN** the build continues with a warning rather than failing, because `org.gradle.configuration-cache.problems=warn` is set alongside `org.gradle.configuration-cache=true`

### Requirement: NYM-VPN-REQ-00137 — The app module declares a stable application identity, SDK envelope, and generated BuildConfig fields
The `app` module SHALL use namespace and `applicationId` `net.nymtech.nymvpn`, `minSdk` 24, `targetSdk` 36, `compileSdk` 37, and native ABI filters exactly `arm64-v8a`, `armeabi-v7a`, `x86_64`; SHALL enable Compose, `BuildConfig`, and `resValues`; SHALL restrict packaged locales to the seventeen-language list returned by `languageList()` and generate a locale config from it; and SHALL emit `BuildConfig.LANGUAGES` (that list as a `String[]`), `BuildConfig.COMMIT_HASH` (the trimmed output of `git rev-parse HEAD`, or `"unknown"` when the command fails or prints nothing), and `BuildConfig.IS_PRERELEASE` (default `false`).

#### Scenario: NYM-VPN-SCE-00471 — Build runs inside a git checkout
- **WHEN** `git rev-parse HEAD` succeeds
- **THEN** `BuildConfig.COMMIT_HASH` equals the full commit hash with surrounding whitespace removed

#### Scenario: NYM-VPN-SCE-00472 — Build runs outside git or git is unavailable
- **WHEN** `git rev-parse HEAD` exits non-zero or prints an empty string
- **THEN** the build does not fail and `BuildConfig.COMMIT_HASH` equals `"unknown"`

#### Scenario: NYM-VPN-SCE-00473 — A translation exists for a locale outside the supported list
- **WHEN** resources are present for a locale not in `languageList()`
- **THEN** they are excluded from the APK by `localeFilters`, and `BuildConfig.LANGUAGES` does not list that locale

#### Scenario: NYM-VPN-SCE-00474 — Dependency metadata in the artifact
- **WHEN** an APK or App Bundle is produced
- **THEN** the Play dependencies-info block is omitted from both because `dependenciesInfo.includeInApk` and `includeInBundle` are `false`

### Requirement: NYM-VPN-REQ-00138 — Four build types produce distinguishable, side-by-side installable variants
The build SHALL define `release`, `debug`, `prerelease`, and `nightly` build types. `release` SHALL be non-debuggable with R8 minification and resource shrinking enabled, VCS info excluded, `proguard-android-optimize.txt` plus `proguard-rules.pro` applied, and the `release` signing config attached. `debug` SHALL disable minification and shrinking, append `.debug` to the application id, and set `app_name` to `NymVPN - Debug`. `prerelease` and `nightly` SHALL inherit from `release`, append `.prerelease` and `.nightly` respectively, set `app_name` to `NymVPN - Pre` and `NymVPN - Nightly`, and `prerelease` alone SHALL set `BuildConfig.IS_PRERELEASE` to `true`. Every build type SHALL publish a `provider` string resource derived from `nymvpn.provider` with a matching suffix (`.debug`, `.pre`, `.nightly`, or none for `release`).

#### Scenario: NYM-VPN-SCE-00475 — Debug and release installed together
- **WHEN** a `debug` and a `release` variant are installed on the same device
- **THEN** they coexist because their application ids differ by the `.debug` suffix and their `provider` authorities differ by `.debug`

#### Scenario: NYM-VPN-SCE-00476 — Prerelease build queries its flag
- **WHEN** code compiled in the `prerelease` build type reads `BuildConfig.IS_PRERELEASE`
- **THEN** the value is `true`; in `release`, `debug`, and `nightly` it is `false`

#### Scenario: NYM-VPN-SCE-00477 — Release variant shrinking
- **WHEN** a `release`, `prerelease`, or `nightly` variant is assembled
- **THEN** classes and resources are shrunk with R8 using the optimize defaults plus the app rules, and the APK is not debuggable

### Requirement: NYM-VPN-REQ-00139 — Distribution channel is selected by a single product-flavor dimension
The build SHALL define one flavor dimension `type` with flavors `fdroid`, `general`, and `mock`; SHALL expose the selected flavor as `BuildConfig.FLAVOR` with the literal values `"fdroid"`, `"general"`, or `"mock"`; SHALL apply `fdroid-rules.pro` to every variant through `defaultConfig` and additionally apply `proguard-rules.pro` for the `general` flavor; SHALL append `.mock` to the application id for the `mock` flavor; and SHALL disable every `mock` variant whose build type is not `debug`.

#### Scenario: NYM-VPN-SCE-00478 — Mock release is requested
- **WHEN** a task such as `assembleMockRelease` is requested
- **THEN** the variant is disabled by `beforeVariants` and no such output exists; only `mockDebug` is buildable

#### Scenario: NYM-VPN-SCE-00479 — Mock debug application id
- **WHEN** the `mockDebug` variant is assembled
- **THEN** its application id is `net.nymtech.nymvpn.mock.debug`, the id the Maestro flows target

#### Scenario: NYM-VPN-SCE-00480 — F-Droid flavor keep rules
- **WHEN** an `fdroid` release variant is shrunk
- **THEN** only `fdroid-rules.pro` (via `defaultConfig`) and the release `proguard-rules.pro` are applied; the `general` flavor's additional `proguard-rules.pro` is not

#### Scenario: NYM-VPN-SCE-00481 — Play Billing is scoped to the general flavor
- **WHEN** the `fdroid` or `mock` flavor is assembled
- **THEN** `billing-client` is not on the compile/runtime classpath, because `:billing` declares it only through `generalImplementation`

### Requirement: NYM-VPN-REQ-00140 — Output APKs and version names encode flavor, build type, and nightly timestamp
For every variant the build SHALL compute a version string equal to `<VERSION_NAME>-<buildType>` for non-nightly variants and `<VERSION_NAME>-nightly.<timestamp>` for `nightly`, where `<timestamp>` is the `NIGHTLY_TIMESTAMP` environment variable when set and non-blank and otherwise the current UTC time formatted `yyyyMMddHHmm`; SHALL set the variant's `versionName` to that string; SHALL name the output file `nym-vpn-<flavor>-<version>.apk`; and SHALL publish the same base name as `BuildConfig.APP_NAME` and as the `fullVersionName` string resource.

#### Scenario: NYM-VPN-SCE-00482 — Nightly build orchestrated by CI
- **WHEN** `NIGHTLY_TIMESTAMP=202609120300` is exported and `assembleFdroidNightly` runs
- **THEN** the APK is named `nym-vpn-fdroid-<VERSION_NAME>-nightly.202609120300.apk` and its `versionName` ends in `nightly.202609120300`

#### Scenario: NYM-VPN-SCE-00483 — Nightly build without an orchestrator timestamp
- **WHEN** `NIGHTLY_TIMESTAMP` is unset or blank
- **THEN** the timestamp is generated at configuration time from the UTC clock in `yyyyMMddHHmm` form

#### Scenario: NYM-VPN-SCE-00484 — General release build
- **WHEN** `assembleGeneralRelease` runs
- **THEN** the APK is named `nym-vpn-general-<VERSION_NAME>-release.apk` and `BuildConfig.APP_NAME` equals `nym-vpn-general-<VERSION_NAME>-release`

### Requirement: NYM-VPN-REQ-00141 — Release signing credentials are sourced from the environment, then a local file, then a blank template
The `release` signing config SHALL read `SIGNING_STORE_PASSWORD`, `SIGNING_KEY_ALIAS`, `SIGNING_KEY_PASSWORD`, and `KEY_STORE_PATH` from environment variables first; when a variable is absent it SHALL fall back to `app/signing.properties`; and when that file does not exist it SHALL fall back to the checked-in `app/signing_template.properties`, whose credential values are empty and whose `KEY_STORE_PATH` is `/`. The `signing.properties` file, keystores (`*.jks`, `*.keystore`), and `local.properties` MUST be excluded from version control.

#### Scenario: NYM-VPN-SCE-00485 — CI pipeline build
- **WHEN** all four signing variables are present in the environment
- **THEN** the keystore path and credentials come from the environment and `signing.properties` is not consulted

#### Scenario: NYM-VPN-SCE-00486 — Local developer with signing.properties
- **WHEN** no signing environment variables are set and `app/signing.properties` exists
- **THEN** values are read from that file

#### Scenario: NYM-VPN-SCE-00487 — No credentials available
- **WHEN** neither environment variables nor `signing.properties` exist
- **THEN** configuration succeeds using the template's empty values and `/` keystore path, and signing a release artifact fails only when the signing task actually runs

### Requirement: NYM-VPN-REQ-00142 — Shrinking preserves the FFI, JNA, navigation, and inter-module boundaries
The keep rules SHALL prevent R8 from removing or renaming: in `core`, `net.nymtech.vpn.**`, the UniFFI packages `nym_vpn_lib.**` and `nym_vpn_lib_types.**`, `org.rustls.platformverifier.**` (with descriptor classes), `com.sun.jna.**` and any class implementing a JNA interface, and the boxed/collection types `Boolean`, `Integer`, `String`, `InetAddress`, `InetSocketAddress`, `ArrayList`, and `Parcelable`; in `connectivity`, `net.nymtech.connectivity.**` and `net.nymtech.vpn.backend.**`; in `billing`, `net.nymtech.billing.**`; in `logcatter`, `net.nymtech.logcatutil.**`; and in `app`, `net.nymtech.nymvpn.ui.Route`, all `Route$*` nested classes, `net.nymtech.nymvpn.ui.screens.permission.Permission`, the fields of DataStore protobuf `GeneratedMessageLite` subclasses, and the generic signatures of `retrofit2.Call`, `retrofit2.Response`, and `kotlin.coroutines.Continuation`. Each library module SHALL ship these rules as `consumer-rules.pro` so consumers inherit them, and the app SHALL keep debug symbols for all packaged `.so` files.

#### Scenario: NYM-VPN-SCE-00488 — UniFFI callback crosses the boundary in a release build
- **WHEN** Rust code in `nym_vpn_lib` invokes a generated Kotlin binding class or a JNA-implemented interface
- **THEN** the class and its members are present under their original names because the `core` consumer rules keep them

#### Scenario: NYM-VPN-SCE-00489 — Navigation route deserialised at runtime
- **WHEN** Compose navigation reflects on a `net.nymtech.nymvpn.ui.Route` subclass in a shrunk build
- **THEN** the class and all its members are retained by the `-keep class net.nymtech.nymvpn.ui.Route$* { *; }` rule

#### Scenario: NYM-VPN-SCE-00490 — Library module consumed by the app
- **WHEN** `:app` depends on `:core`, `:connectivity`, `:billing`, or `:logcatter`
- **THEN** that module's `consumer-rules.pro` is merged into the app's R8 configuration automatically

#### Scenario: NYM-VPN-SCE-00491 — Native crash in a release APK
- **WHEN** a native library packaged in the APK crashes
- **THEN** its symbols are available for symbolication because `jniLibs.keepDebugSymbols` matches `**/*.so`

### Requirement: NYM-VPN-REQ-00143 — The core module builds the native Rust library via a Makefile-driven task and cleans stale native binaries
The `core` module SHALL register a `buildDeps` task that invokes `make -C <repo-root>/nym-vpn-core -f Android.mk`, SHALL make `preBuild` depend on it unless the `buildDeps` Gradle property is `"false"`, SHALL resolve the NDK home from `ANDROID_NDK_HOME`, then the `android.ndkDirectory` Gradle property, then the highest-versioned subdirectory of the SDK's `ndk/` directory, and SHALL fail the task when no NDK home or toolchain directory is found; SHALL pass a `RELEASE` environment variable derived from the `releaseBuild` Gradle property or from whether the requested task names contain `release`, `prerelease`, or `nightly`; and SHALL register a `cleanJniLibs` task, wired to `clean`, that deletes all `.so` files under `core/src/main/jniLibs`.

#### Scenario: NYM-VPN-SCE-00492 — NDK home is not configured
- **WHEN** neither `ANDROID_NDK_HOME` nor `android.ndkDirectory` is set and no `ndk` subdirectory exists under the SDK directory
- **THEN** the `buildDeps` task throws an exception before invoking `make`

#### Scenario: NYM-VPN-SCE-00493 — A release-family variant is assembled
- **WHEN** a requested task name contains `release`, `prerelease`, or `nightly`
- **THEN** `buildDeps` invokes `make` with `RELEASE=true` in its environment

#### Scenario: NYM-VPN-SCE-00494 — Project is cleaned
- **WHEN** the `clean` task runs
- **THEN** `cleanJniLibs` deletes every `.so` file under `core/src/main/jniLibs`

### Requirement: NYM-VPN-REQ-00144 — ktlint and detekt are enforced on every module and skip generated bindings
The root build SHALL apply the ktlint and detekt Gradle plugins to every subproject. ktlint SHALL run in Android mode with experimental rules enabled, fail the build on violations (`ignoreFailures=false`), include only `**/kotlin/**`, and exclude `**/generated/**`, `**/nym_vpn_lib/**`, `**/nym_vpn_lib_types/**`, `**/tun_provider/**`, and `**/nym_bridges_types/**`. detekt SHALL analyse `src/main/java` and `src/main/kotlin`, build upon the default config with `config/detekt.yml`, exclude the same four generated-binding directories, and enforce at least: `MaxLineLength` 150 (excluding package and import statements), `CyclomaticComplexMethod` allowed complexity 26 ignoring `@Composable`, `NestedBlockDepth` 6, `ComplexCondition` 5, `ThrowsCount` 5, the `STOPSHIP` forbidden comment, and the `ru.kode` Compose rule set (`ReusedModifierInstance`, `PublicComposablePreview`, `TopLevelComposableFunctions`, `ComposableFunctionName`, `ModifierDefaultValue`, `MissingModifierDefaultValue`, `UnnecessaryEventHandlerParameter`, `ComposableEventParameterNaming`, `ConditionCouldBeLifted`). The root build SHALL also disable every task whose name contains `ArtProfile`.

#### Scenario: NYM-VPN-SCE-00495 — A generated UniFFI file violates a style rule
- **WHEN** ktlint or detekt runs over a module containing `nym_vpn_lib/` or `nym_bridges_types/` sources
- **THEN** those files are skipped and produce no findings

#### Scenario: NYM-VPN-SCE-00496 — A composable is named in lower camel case
- **WHEN** detekt runs over a function annotated `@Composable`
- **THEN** `FunctionNaming` and `CyclomaticComplexMethod` do not report it because both ignore the `Composable` annotation, while `ComposableFunctionName` from the Compose rule set applies

#### Scenario: NYM-VPN-SCE-00497 — Line exceeds 150 characters
- **WHEN** a non-import, non-package Kotlin line exceeds 150 characters
- **THEN** detekt reports `MaxLineLength` and, because `ignoreFailures` is false for ktlint and detekt is applied per module, the CI check fails

#### Scenario: NYM-VPN-SCE-00498 — Baseline profile task is scheduled
- **WHEN** the Android Gradle plugin registers a task containing `ArtProfile` in its name
- **THEN** the task is disabled after evaluation and does not run

### Requirement: NYM-VPN-REQ-00145 — Source formatting follows the shared editorconfig with Compose-friendly ktlint exceptions
The repository SHALL declare a root `.editorconfig` that uses UTF-8, tab indentation with size 4, a 200-character maximum line length, trailing-whitespace trimming, and a final newline for all files; for `*.kt` and `*.kts` it SHALL set `ktlint_code_style = android_studio`, allow trailing commas on declaration and call sites, and disable the ktlint rules `filename`, `no-wildcard-imports`, `function-naming`, `property-naming`, `package-naming`, and `import-ordering`, with function-naming additionally ignored for functions annotated `Composable`.

#### Scenario: NYM-VPN-SCE-00499 — A Kotlin file is indented with spaces
- **WHEN** ktlint formats or checks a `.kt` file indented with spaces
- **THEN** it is reported or rewritten to tabs, matching `indent_style = tab`

#### Scenario: NYM-VPN-SCE-00500 — A file uses a wildcard import
- **WHEN** ktlint checks a Kotlin file containing `import foo.*`
- **THEN** no violation is reported because `ktlint_standard_no-wildcard-imports` is disabled

### Requirement: NYM-VPN-REQ-00146 — Third-party dependency licenses and versions are constrained centrally
The `app` module SHALL run the Licensee plugin and allow only dependencies licensed `MIT`, `Apache-2.0`, or `BSD-3-Clause`, plus two explicitly allowed license URLs (the Android SDK terms and the zxing-android-embedded `COPYING` file); SHALL generate the open-source license asset through the Gross plugin (`enableAndroidAssetGeneration`); and all modules SHALL reference dependency and plugin versions through the single `gradle/libs.versions.toml` catalog, which pins among others AGP `9.4.0`, Kotlin `2.4.10`, KSP `2.3.11`, Hilt `2.60.1`, Compose BOM `2026.03.00`, JNA `5.18.1`, Sentry `8.55.0`, Play Billing `8.3.0`, detekt `2.0.0-alpha.6`, and ktlint plugin `14.2.0`.

#### Scenario: NYM-VPN-SCE-00501 — A GPL-licensed dependency is added
- **WHEN** a new dependency whose declared license is not MIT, Apache-2.0, or BSD-3-Clause and whose license URL is not one of the two allowed URLs is added to `:app`
- **THEN** the Licensee check fails the build

#### Scenario: NYM-VPN-SCE-00502 — The zxing barcode library is analysed
- **WHEN** Licensee evaluates `com.journeyapps:zxing-android-embedded`
- **THEN** it passes via the allowed `COPYING` URL even though its license is expressed as a URL rather than an SPDX id

#### Scenario: NYM-VPN-SCE-00503 — A module hardcodes a dependency version
- **WHEN** a module references a library not through `libs.*`
- **THEN** it diverges from the catalog convention and the version is not centrally updatable; every current module reference uses the catalog

### Requirement: NYM-VPN-REQ-00147 — Maestro flows validate the mock-flavor UI from a clean, permission-granted launch
The Maestro suite SHALL target application id `net.nymtech.nymvpn.mock.debug`, SHALL clear app state at the start of every flow, and SHALL reach the home screen through the `open_app` subflow, which launches with `clearState: true` and all permissions allowed, dismisses the system `Connection request` dialog with `OK` if shown, waits up to 20 seconds for the `Help us improve NymVPN` prompt and taps `Continue`, then waits up to 20 seconds for the `Connect` button. The `connect` subflow SHALL tap `Connect` and dismiss the `Connection request` (`OK`) and `For best connection` (`Skip`) dialogs when present. Flows SHALL assert that the disconnected home screen shows `NOT PROTECTED`, `Fast`, `Mixnet`, `Entry server`, `Exit server`, `Connect`, and `Settings`; that connecting in Fast mode reaches `FAST MODE PROTECTION` with a `Disconnect` button within 30 seconds and disconnecting returns to `NOT PROTECTED`; that the Fast/Mixnet mode selection survives navigating to Settings and back; and that selecting `Germany` as exit and `United States` as entry from the `Search location or server` picker shows those names on the home screen before connecting.

#### Scenario: NYM-VPN-SCE-00504 — Fresh launch on the mock build
- **WHEN** any flow starts on a device with the mock debug build installed
- **THEN** app data is cleared, permissions are pre-granted, telemetry consent is dismissed via `Continue`, and the flow proceeds only once `Connect` is visible

#### Scenario: NYM-VPN-SCE-00505 — Fast mode round trip
- **WHEN** `connect_disconnect.yaml` taps `Fast`, runs the connect subflow, then taps `Disconnect`
- **THEN** `FAST MODE PROTECTION` and `Disconnect` appear within 30 seconds, and after disconnecting `NOT PROTECTED` and `Connect` appear within 30 seconds

#### Scenario: NYM-VPN-SCE-00506 — Mode choice persists across navigation
- **WHEN** `mode_selection.yaml` taps `Mixnet`, opens `Settings`, and presses back
- **THEN** `Mixnet` and `Connect` are still visible on the home screen

#### Scenario: NYM-VPN-SCE-00507 — Node search and no-results state
- **WHEN** the location picker search receives `Entry-DE-01` or a non-existent country name
- **THEN** `Mock-Entry-DE-01` appears for the partial match, `No results found.` appears for the miss with `Germany` hidden, and tapping `Clear text` restores the unfiltered list

### Requirement: NYM-VPN-REQ-00148 — Maestro flows cover node details, settings surfaces, and the account lifecycle
The suite SHALL verify that the `Info` action next to `Mock-Entry-DE-01` opens a `Server details` screen showing `Berlin, Berlin, Germany`, the privacy features `Mixnet`, `Streaming & IP`, `Datacenter IP`, `Anti-censorship`, `Standard protocol`, performance rows `Overall performance`/`High`, `Server load`/`Medium`, `Uptime`, exit addresses `91.198.174.192` and `2a02:26f0::2`, `AS3320` / `Deutsche Telekom AG`, and a `Nym build version`, and that `Select node` returns to a `NOT PROTECTED` home screen; that the Settings screen lists `Account`, `Passphrase`, `Support & feedback`, `Kill switch`, `Ad blocking`, `LAN bypass`, `Customize DNS`, `Mixnet tuning`, `Split tunneling`, `Geo Exclusion`, `Anti-censorship`, `Appearance`, `Notifications`, `App shortcuts`, `Launch at startup`, `Power management`, `Logs & data`, `Legal`, `Quit NymVPN`, `Log out`, and an `App version:` line; that Anti-censorship offers `Enhanced connection (QUIC)`, `Minimal obfuscation (AmneziaWG)`, and `Stealth API connect`; that DNS customization hides `9.9.9.9` until `View default DNS` and persists an added `192.168.1.1` after `Save changes`; that the passphrase screen reveals `Copy passphrase`, `Download`, and `Save to password manager` and returns to Settings after the acknowledgement checkbox and `Continue`; that Display theme offers `Automatic`, `Dark theme`, `Light theme`; and that logging out via `Account` -> `Log out` -> `Log out of this device?` reaches the `Welcome!` sheet from which `Login to my account` -> `Log in with 24 words` with a mnemonic returns to a `Connect` / `NOT PROTECTED` home screen within 30 seconds.

#### Scenario: NYM-VPN-SCE-00508 — Server details for the mock German entry node
- **WHEN** `node_info.yaml` searches `Mock-Entry-DE-01` and taps its `Info` control
- **THEN** `Server details` shows `Berlin, Berlin, Germany`, `91.198.174.192`, `2a02:26f0::2`, `AS3320`, `Deutsche Telekom AG`, and the build version `5mZ8G2XrYF8nW7AqH2kP3DsV9uQ4JrL1tC6bN0eMfYw`

#### Scenario: NYM-VPN-SCE-00509 — Custom DNS server is saved
- **WHEN** `customize_dns.yaml` enters `192.168.1.1`, taps `Add`, then `Save changes`
- **THEN** `192.168.1.1` remains visible on the DNS customization screen

#### Scenario: NYM-VPN-SCE-00510 — Logout and mnemonic login
- **WHEN** `login_mnemonic.yaml` logs out to `Welcome!`, chooses `Log in with 24 words`, enters the test mnemonic, and taps `Login`
- **THEN** `Connect` appears within 30 seconds and the home screen reads `NOT PROTECTED`

#### Scenario: NYM-VPN-SCE-00511 — Sign-up and login sheet navigation
- **WHEN** `create_account_navigation.yaml` taps `Sign Up` and then presses back, then taps `Login to my account` and presses back
- **THEN** `Anonymous account` and `Sign up with socials` are shown for sign-up, and after the first back `Login to my account` reappears; `Log in with 24 words` and `Log in using socials` are shown for login, and after the second back `Welcome!` is visible again

### Requirement: NYM-VPN-REQ-00149 — Generated bindings, native libraries, and build outputs are excluded from version control
The `.gitignore` set SHALL exclude build outputs (`build/`, `*.apk`, `*.aab`, `*.aar`, `*.dex`, `*.class`), IDE state (`.idea/`, `*.iml`, `.kotlin`), `local.properties`, keystores, all `*.so` files except `libjnidispatch.so`, the Maestro debug output directory `maestro/tests/`, and the generated UniFFI Kotlin bindings under `core/src/main/java/net/nymtech/vpn/nym_vpn_lib/`, `nym_vpn_lib_types/`, and `nym_bridges_types/` together with `core/src/main/assets/licenses_rust.json`; and SHALL re-include the vendored `core/libs/rustls-maven/**/*.aar` archives.

#### Scenario: NYM-VPN-SCE-00512 — UniFFI bindings are regenerated
- **WHEN** the Rust build regenerates Kotlin files under `core/src/main/java/net/nymtech/vpn/nym_vpn_lib/`
- **THEN** `git status` shows no changes for those files

#### Scenario: NYM-VPN-SCE-00513 — A native library is built into jniLibs
- **WHEN** `libvpn.so` or another `.so` appears in a module
- **THEN** it is ignored, while `libjnidispatch.so` (the JNA dispatcher) is tracked

#### Scenario: NYM-VPN-SCE-00514 — Vendored platform-verifier AAR
- **WHEN** an `.aar` is placed under `core/libs/rustls-maven/`
- **THEN** it is tracked despite the global `*.aar` ignore rule

### Requirement: NYM-VPN-REQ-00437 — The tunnel engine runs in-process inside the app's own foreground VpnService, with no separate daemon or RPC layer
The Android client SHALL host the `nym-vpn-lib` engine (`NymVpnService`) directly inside its own `net.nymtech.vpn.backend.service.VpnService` process rather than in a separate privileged process reached over an IPC or RPC channel. `VpnCoreController.ensureCoreInitialized` SHALL construct the engine in-process via `NymVpnService.newService(initialConfig, env, service)`, passing the `VpnService` instance itself as both the `tunProvider` and `connectivityMonitor`, and SHALL obtain a `NymVpnServiceCommandSender` from that same in-process instance for all subsequent engine commands (connect, disconnect, config reads/writes). No gRPC client, socket, or other cross-process transport SHALL be used to reach the engine.
- **Implementation**: `VpnService::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/service/VpnService.kt`
- **Implementation**: `VpnCoreController::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/controller/VpnCoreController.kt`
- **Implementation**: `VpnCoreController.ensureCoreInitialized::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/controller/VpnCoreController.kt`
- **Implementation**: `LifecycleVpnService::nym-vpn-android/core/src/main/java/net/nymtech/vpn/util/LifecycleVpnService.kt`

#### Scenario: NYM-VPN-SCE-01473 — Engine is constructed without any IPC transport
- **WHEN** `VpnService.onCreate` builds a `VpnCoreController` and a caller later triggers `ensureCoreInitialized`
- **THEN** `NymVpnService.newService` is called with the `VpnService` object itself, and the returned `NymVpnServiceCommandSender` is invoked directly on the same call stack (via `suspend` calls), with no socket, gRPC stub, or other cross-process channel involved

#### Scenario: NYM-VPN-SCE-01474 — Engine commands go through the in-process command sender
- **WHEN** `VpnCoreController.connectLocked`, `disconnectLocked`, or `applyUpdateLocked` needs to talk to the Rust engine
- **THEN** it calls `requireCoreSender { ... }`, which awaits `initialized` and invokes the method directly on the `NymVpnServiceCommandSender` obtained from the in-process `NymVpnService`

### Requirement: NYM-VPN-REQ-00438 — The Compose UI reaches VpnCoreController by binding to VpnService, not through any daemon RPC
The app process SHALL obtain a handle to `VpnCoreController`'s operations by binding to `VpnService` with `Context.bindService` and reading a `VpnServiceApi` off the returned `VpnService.LocalBinder`, rather than through a remote daemon connection. `VpnServiceApiImpl` SHALL implement every `VpnServiceApi` method except `systemBlocksWithoutVpn` by delegating to the bound `VpnCoreController` instance living inside that same `VpnService` object.
`VpnServiceApiImpl.systemBlocksWithoutVpn` SHALL NOT go through `VpnCoreController`. It SHALL return the result of the `lockdownProbe` function that `VpnService` supplies when it constructs the API. That function is `VpnService`'s own `systemBlocksWithoutVpn`, which returns `isAlwaysOn && isLockdownEnabled` on Android Q and later, and `null` on earlier versions.
- **Implementation**: `VpnServiceConnectionManager::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/backend/VpnServiceConnectionManager.kt`
- **Implementation**: `VpnServiceConnectionManager.awaitApi::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/backend/VpnServiceConnectionManager.kt`
- **Implementation**: `VpnServiceConnectionManager.bindServiceInternal::nym-vpn-android/app/src/main/java/net/nymtech/nymvpn/manager/backend/VpnServiceConnectionManager.kt`
- **Implementation**: `VpnServiceApiImpl::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/api/VpnServiceApiImpl.kt`
- **Implementation**: `VpnService.onBind::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/service/VpnService.kt`
- **Implementation**: `VpnService.onCreate::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/service/VpnService.kt`
- **Implementation**: `VpnService.systemBlocksWithoutVpn::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/service/VpnService.kt`

#### Scenario: NYM-VPN-SCE-01475 — App binds to the local VpnService instead of dialing a remote endpoint
- **WHEN** `VpnServiceConnectionManager.awaitApi` is called with no cached API
- **THEN** it calls `bindServiceInternal`, which starts an `Intent(context, VpnService::class.java)` bind with `Context.BIND_AUTO_CREATE`, and on `onServiceConnected` casts the returned `IBinder` to `VpnService.LocalBinder` to obtain the `VpnServiceApi`

#### Scenario: NYM-VPN-SCE-01476 — API calls delegate straight into the in-process controller
- **WHEN** the app calls `VpnServiceApi.connect()`, `disconnect()`, or any account/config method on the bound API
- **THEN** `VpnServiceApiImpl` forwards the call unchanged to `VpnCoreController` (e.g. `core.connect()`, `core.requireCoreSender { ... }`) running inside the same `VpnService` process the app is bound to

#### Scenario: NYM-VPN-SCE-01629 — Lockdown query is answered by VpnService, not the controller
- **WHEN** the app calls `VpnServiceApi.systemBlocksWithoutVpn()` on the bound API
- **THEN** `VpnServiceApiImpl` returns the value of its `lockdownProbe`, which is `VpnService.systemBlocksWithoutVpn`: `isAlwaysOn && isLockdownEnabled` on Android Q or later, and `null` on earlier versions, with no call into `VpnCoreController`

### Requirement: NYM-VPN-REQ-00439 — VpnService runs as a foreground service whose persistent notification tracks tunnel state
`VpnService` SHALL promote itself to a foreground service via `VpnForegroundController.promoteMinimal` whenever it is started from the system VPN entry point, an always-on start, or an explicit connect request, and SHALL keep the foreground notification's content synchronized with the tunnel state by calling `VpnForegroundController.updateForegroundNotification` from `VpnCoreController.publishState` and from `TunnelEvent.ConfigChanged` handling. On disconnect, revoke, or service destruction it SHALL stop the foreground state and cancel the notification.
When the service is destroyed, `VpnService.onDestroy` SHALL call `VpnCoreController.release()`, which publishes `Tunnel.State.Down` and then marks the controller as released. Once released, the controller SHALL NOT update the foreground notification from `publishState` or tunnel events, `connectLocked` SHALL return `ConnectResult.NotReady` without promoting the service once the `VpnService.prepare` checks pass, and `disconnectLocked` SHALL NOT close the tunnel interface, stop the foreground state, or cancel the notification, because these are shared with any replacement service.
- **Implementation**: `VpnForegroundController::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/controller/VpnForegroundController.kt`
- **Implementation**: `VpnForegroundController.promoteMinimal::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/controller/VpnForegroundController.kt`
- **Implementation**: `VpnForegroundController.updateForegroundNotification::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/controller/VpnForegroundController.kt`
- **Implementation**: `VpnCoreController.publishState::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/controller/VpnCoreController.kt`
- **Implementation**: `VpnService.updateForegroundNotification::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/service/VpnService.kt`
- **Implementation**: `VpnCoreController.release::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/controller/VpnCoreController.kt`
- **Implementation**: `VpnCoreController.connectLocked::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/controller/VpnCoreController.kt`
- **Implementation**: `VpnCoreController.disconnectLocked::nym-vpn-android/core/src/main/java/net/nymtech/vpn/backend/controller/VpnCoreController.kt`

#### Scenario: NYM-VPN-SCE-01477 — Always-on or API start promotes the service to foreground
- **WHEN** `VpnService.onStartCommand` receives `ACTION_START_FROM_API`, `ACTION_START_FOREGROUND`, or detects an always-on start
- **THEN** it calls `foreground.promoteMinimal(...)`, which starts the service in the foreground with the VPN foreground notification ID before any tunnel state changes

#### Scenario: NYM-VPN-SCE-01478 — Tunnel state changes are reflected in the notification
- **WHEN** `VpnCoreController.publishState` records a new `Tunnel.State` while the controller has not been released
- **THEN** it calls `service.updateForegroundNotification(newState)`, which delegates to `VpnForegroundController.updateForegroundNotification` to refresh the persistent notification's content for that state

#### Scenario: NYM-VPN-SCE-01479 — Disconnecting tears down the foreground notification
- **WHEN** `VpnCoreController.disconnectLocked` completes successfully while the controller has not been released
- **THEN** it calls `foreground.stopForegroundSafely()` and `foreground.cancelForegroundNotificationSafely()`, removing the foreground state and dismissing the notification

#### Scenario: NYM-VPN-SCE-01630 — Released controller no longer touches the foreground notification
- **WHEN** `VpnCoreController.release()` has been called from `VpnService.onDestroy`
- **THEN** `publishState` returns without updating the notification, `connectLocked`, once the `VpnService.prepare` checks pass, returns `ConnectResult.NotReady` without calling `promoteMinimal`, and `disconnectLocked` skips the tun close, `stopForegroundSafely` and `cancelForegroundNotificationSafely`
