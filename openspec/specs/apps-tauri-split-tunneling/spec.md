# split-tunneling

## Purpose

The `split-tunneling` screen in the desktop `nym-vpn-app` (Tauri + React) lets a user choose which installed applications bypass the VPN tunnel. It queries the Tauri backend for platform support and the installed-app list, renders the apps grouped alphabetically with a jump sidebar, and exposes platform-specific controls: on Windows a global enable switch plus per-app include/exclude toggles; on Linux a per-app launcher that spawns the application through the `nym-exclude` sidecar so it runs outside the tunnel. Users can also register or remove custom applications via a native file dialog. Every backend failure is surfaced as an error toast rather than an exception, and confirmation dialogs guard launching known-problematic apps and removing custom apps.

## Requirements

### Requirement: NYM-VPN-REQ-00288 — Screen initialises from backend support and app list
The system SHALL, on mount, invoke the Tauri command `is_split_tunnel_supported` and, only when it returns `true`, invoke `get_app_list` to load the installed applications; while either call is in flight it SHALL render a spinner, and when support is `false` it SHALL render the text "Split tunneling is not supported on this platform" instead of the controls.
- **Implementation**: `useSplitTunnel::nym-vpn-app/src/screens/settings/split-tunneling/utils/useSplitTunnel.ts`
- **Implementation**: `SplitTunneling::nym-vpn-app/src/screens/settings/split-tunneling/SplitTunneling.tsx`

#### Scenario: NYM-VPN-SCE-00980 — Platform supports split tunneling
- **WHEN** `is_split_tunnel_supported` resolves to `true`
- **THEN** `get_app_list` is invoked, its result becomes the installed-app list, and the loading spinner is replaced by the split-tunneling controls

#### Scenario: NYM-VPN-SCE-00981 — Platform does not support split tunneling
- **WHEN** `is_split_tunnel_supported` resolves to `false`
- **THEN** `get_app_list` is not invoked and the screen shows only the unsupported-platform message

#### Scenario: NYM-VPN-SCE-00982 — Backend query fails
- **WHEN** either `is_split_tunnel_supported` or `get_app_list` rejects
- **THEN** an error toast titled with the `errors:split-tunnel.failed-to-get-app-list` string is shown and the spinner is dismissed

### Requirement: NYM-VPN-REQ-00289 — Each app is presented with a derived tunnel state
The system SHALL map every installed `App` to an `AppEntry` whose `state` is `included` when an entry with an equal `path` exists in the store's `splitTunnel.apps` list and `excluded` otherwise, SHALL group entries by the upper-cased first character of `name`, SHALL order the group letters by locale comparison, and SHALL render a sticky sidebar of those letters that scrolls smoothly to the matching section when clicked.
- **Implementation**: `useSplitTunnel::nym-vpn-app/src/screens/settings/split-tunneling/utils/useSplitTunnel.ts`
- **Implementation**: `SplitTunneling::nym-vpn-app/src/screens/settings/split-tunneling/SplitTunneling.tsx`
- **Implementation**: `AppItem::nym-vpn-app/src/screens/settings/split-tunneling/AppItem.tsx`

#### Scenario: NYM-VPN-SCE-00983 — App path is present in the split-tunnel list
- **WHEN** an installed app's `executable_path` equals the `path` of an entry in `splitTunnel.apps`
- **THEN** its `AppEntry.state` is `included`

#### Scenario: NYM-VPN-SCE-00984 — App path is absent from the split-tunnel list
- **WHEN** no entry in `splitTunnel.apps` has a `path` equal to the app's `executable_path`
- **THEN** its `AppEntry.state` is `excluded`

#### Scenario: NYM-VPN-SCE-00985 — Apps are grouped and counted
- **WHEN** the app list contains "Firefox", "Files" and "Chromium"
- **THEN** the header reads the localised "apps" label followed by `(3)`, section "C" precedes section "F", and section "F" lists both Firefox and Files

#### Scenario: NYM-VPN-SCE-00986 — App has no cached icon
- **WHEN** an `AppEntry.icon` is undefined
- **THEN** the item shows the upper-cased first letter of the app name in place of an image

### Requirement: NYM-VPN-REQ-00290 — Windows exposes a global enable switch and per-app toggles
The system SHALL, when the host OS is `windows`, render an enable switch that invokes `set_enable_split_tunnel` with the negated current `enabled` value and dispatches `set-enable-split-tunnel` on success, SHALL show the add-custom-app card and the app list only while `enabled` is true, and SHALL render per-app include/exclude buttons that call `add_app_to_split_tunnel` or `remove_app_from_split_tunnel` with `{ app: { path: executable_path } }`.
- **Implementation**: `SplitTunneling::nym-vpn-app/src/screens/settings/split-tunneling/SplitTunneling.tsx`
- **Implementation**: `useSplitTunnel::nym-vpn-app/src/screens/settings/split-tunneling/utils/useSplitTunnel.ts`
- **Implementation**: `AppItem::nym-vpn-app/src/screens/settings/split-tunneling/AppItem.tsx`

#### Scenario: NYM-VPN-SCE-00987 — Enable switch toggled successfully
- **WHEN** the user toggles the switch while `enabled` is `false`
- **THEN** `set_enable_split_tunnel` is invoked with `{ enabled: true }` and the store receives `set-enable-split-tunnel` with `enabled: true`

#### Scenario: NYM-VPN-SCE-00988 — Enable call fails
- **WHEN** `set_enable_split_tunnel` rejects
- **THEN** an error toast titled `split-tunneling.error.failed-to-enable-split-tunneling` is shown and the store is not updated

#### Scenario: NYM-VPN-SCE-00989 — Excluding an app on Windows
- **WHEN** the user presses the block button on an app whose state is `excluded`
- **THEN** `add_app_to_split_tunnel` is invoked with the app's path and the store's `splitTunnel.apps` gains `{ path }`

#### Scenario: NYM-VPN-SCE-00990 — Toggle is a no-op for the current state
- **WHEN** `add` is called on an app already `included`, or `remove` on an app already `excluded`
- **THEN** no Tauri command is invoked and the store is unchanged

### Requirement: NYM-VPN-REQ-00291 — Linux launches apps outside the tunnel via nym-exclude
The system SHALL, when the host OS is `linux`, always show the add-custom-app card and app list regardless of `enabled`, SHALL hide the Windows include/exclude toggles, and provided the app is neither disabled nor pending confirmation under the Problematic Apps requirement, on item click SHALL spawn the `nym-exclude` sidecar with the argument list produced by `parseExecArgs(executable_path)` and the environment override `GDK_BACKEND=wayland,x11`, recording the child PID under the app name so the item shows a pulsing running indicator.
- **Implementation**: `SplitTunneling::nym-vpn-app/src/screens/settings/split-tunneling/SplitTunneling.tsx`
- **Implementation**: `parseExecArgs::nym-vpn-app/src/screens/settings/split-tunneling/utils/parseExec.ts`
- **Implementation**: `AppItem::nym-vpn-app/src/screens/settings/split-tunneling/AppItem.tsx`

#### Scenario: NYM-VPN-SCE-00991 — Successful launch
- **WHEN** the user clicks an app item on Linux and `command.spawn()` resolves
- **THEN** the child PID is appended to `runningApps[app.name]` and the item's `isRunning` indicator is active

#### Scenario: NYM-VPN-SCE-00992 — Exec string with quoted path
- **WHEN** the app's `executable_path` is `"/opt/My\sApp/app" --flag`
- **THEN** nym-exclude is invoked with arguments `['/opt/My App/app', '--flag']`

#### Scenario: NYM-VPN-SCE-00993 — Spawn throws
- **WHEN** `Command.create` or `spawn()` throws
- **THEN** an error toast titled `split-tunneling.error.failed-to-open-app` is shown and no PID is recorded

#### Scenario: NYM-VPN-SCE-00994 — Process exits
- **WHEN** the spawned process emits `close`
- **THEN** its PID is removed from `runningApps[app.name]` and the key is deleted when no PIDs remain

### Requirement: NYM-VPN-REQ-00292 — Early abnormal exit is reported as a failed launch
The system SHALL treat a launched process as failed when it closes within 2500 ms of spawn with a non-zero exit code, or with a null code and a non-null signal, and SHALL then show an error toast with id `launch-failed-<executable_path>`, title `split-tunneling.error.launch-failed` interpolated with the app name, and a description consisting of buffered stderr lines truncated to 300 characters followed by `...`.
- **Implementation**: `SplitTunneling::nym-vpn-app/src/screens/settings/split-tunneling/SplitTunneling.tsx`

#### Scenario: NYM-VPN-SCE-00995 — Quick non-zero exit
- **WHEN** the process closes with `code: 1` less than 2500 ms after spawn
- **THEN** the launch-failed toast is shown with any captured stderr as its description

#### Scenario: NYM-VPN-SCE-00996 — Killed by signal
- **WHEN** the process closes with `code: null` and `signal: 9` within the window
- **THEN** the launch-failed toast is shown

#### Scenario: NYM-VPN-SCE-00997 — Late or clean exit
- **WHEN** the process closes with `code: 0`, or with a non-zero code after 2500 ms
- **THEN** no launch-failed toast is shown and only the PID bookkeeping runs

#### Scenario: NYM-VPN-SCE-00998 — Long stderr output
- **WHEN** the joined stderr text exceeds 300 characters
- **THEN** the toast description is the first 300 characters followed by `...`

### Requirement: NYM-VPN-REQ-00293 — Problematic apps are disabled or gated behind a confirmation
The system SHALL compare the basename of `executable_path` against `PROBLEMATIC_APPS.DISABLED` (`gnome-terminal`) and `PROBLEMATIC_APPS.WITH_WARNING` (Firefox, Chromium, Brave, Chrome, Opera, MATE and XFCE terminals); a disabled app SHALL be rendered at half opacity with a warning label and its launch SHALL be a no-op, while a warning app SHALL open `LaunchConfirmDialog` before its first launch and launch directly when it already has running PIDs.
- **Implementation**: `SplitTunneling::nym-vpn-app/src/screens/settings/split-tunneling/SplitTunneling.tsx`
- **Implementation**: `AppItem::nym-vpn-app/src/screens/settings/split-tunneling/AppItem.tsx`
- **Implementation**: `Props::nym-vpn-app/src/screens/settings/split-tunneling/LaunchConfirmDialog.tsx`

#### Scenario: NYM-VPN-SCE-00999 — Disabled app clicked
- **WHEN** the user clicks an app whose basename is `gnome-terminal`
- **THEN** nothing is spawned and the item remains styled `cursor-not-allowed opacity-50` with the `split-tunneling.problematic-app` label

#### Scenario: NYM-VPN-SCE-01000 — Warning app launched for the first time
- **WHEN** the user clicks `firefox` and `runningApps['Firefox']` is empty
- **THEN** `LaunchConfirmDialog` opens with `appName` "Firefox" and nothing is spawned yet

#### Scenario: NYM-VPN-SCE-01001 — Launch confirmed
- **WHEN** the user presses the dialog's launch button
- **THEN** the pending app is spawned and the dialog closes

#### Scenario: NYM-VPN-SCE-01002 — Warning app already running
- **WHEN** the user clicks `firefox` while at least one PID is recorded for it
- **THEN** the app is spawned immediately without a confirmation dialog

### Requirement: NYM-VPN-REQ-00294 — Custom apps can be added through a native dialog
The system SHALL, when the add-custom-app card is pressed, invoke `add_custom_split_tunnel_app`; on a non-null result it SHALL re-invoke `get_app_list`, replace the installed-app list, and show an info toast `split-tunneling.custom-app-added` with the app's name; a null result SHALL be treated as user cancellation with no side effects.
- **Implementation**: `useSplitTunnel::nym-vpn-app/src/screens/settings/split-tunneling/utils/useSplitTunnel.ts`
- **Implementation**: `SplitTunneling::nym-vpn-app/src/screens/settings/split-tunneling/SplitTunneling.tsx`

#### Scenario: NYM-VPN-SCE-01003 — User selects an executable
- **WHEN** `add_custom_split_tunnel_app` resolves to an `App` named "MyTool"
- **THEN** the app list is refreshed and an info toast names "MyTool"

#### Scenario: NYM-VPN-SCE-01004 — User cancels the file dialog
- **WHEN** `add_custom_split_tunnel_app` resolves to `null`
- **THEN** no list refresh occurs and no toast is shown

#### Scenario: NYM-VPN-SCE-01005 — Backend rejects with a keyed error
- **WHEN** the command rejects with a `BackendError` carrying `key`
- **THEN** an error toast titled with the translated error key is shown; without a key the title is `split-tunneling.error.failed-to-add-custom-app`

### Requirement: NYM-VPN-REQ-00295 — Custom apps are removed only after confirmation
The system SHALL render a remove button only on items whose `is_custom` is true, SHALL open `RemoveConfirmDialog` with the app name when it is pressed without triggering the item's launch handler, and on confirmation SHALL invoke `remove_custom_split_tunnel_app` with `{ path: executable_path }` followed by a `get_app_list` refresh.
- **Implementation**: `AppItem::nym-vpn-app/src/screens/settings/split-tunneling/AppItem.tsx`
- **Implementation**: `SplitTunneling::nym-vpn-app/src/screens/settings/split-tunneling/SplitTunneling.tsx`
- **Implementation**: `useSplitTunnel::nym-vpn-app/src/screens/settings/split-tunneling/utils/useSplitTunnel.ts`
- **Implementation**: `Props::nym-vpn-app/src/screens/settings/split-tunneling/RemoveConfirmDialog.tsx`

#### Scenario: NYM-VPN-SCE-01006 — Remove button pressed
- **WHEN** the user presses the close icon on a custom app
- **THEN** the click does not propagate to the launch handler and `RemoveConfirmDialog` opens naming the app

#### Scenario: NYM-VPN-SCE-01007 — Removal confirmed
- **WHEN** the user presses the dialog's remove button
- **THEN** `remove_custom_split_tunnel_app` is invoked with the app's path, the app list is refreshed, and the dialog closes

#### Scenario: NYM-VPN-SCE-01008 — Removal cancelled
- **WHEN** the user presses cancel or dismisses the dialog
- **THEN** no command is invoked and the pending app is cleared

#### Scenario: NYM-VPN-SCE-01009 — Removal fails
- **WHEN** `remove_custom_split_tunnel_app` rejects
- **THEN** an error toast is shown using the backend error key when present, otherwise `split-tunneling.error.failed-to-remove-custom-app`

### Requirement: NYM-VPN-REQ-00296 — Info dialog explains routing modes per platform
The system SHALL render `InfoDialog` when the shared dialog context reports `split-tunneling-info` as open, SHALL choose the Linux or Windows description string based on the host OS, SHALL show a brand-coloured dot (Linux) or block icon (Windows) for the "direct" mode and a black dot or shield icon for the "via NymVPN" mode, and SHALL close the dialog via the context when the primary button is pressed.
- **Implementation**: `Props::nym-vpn-app/src/screens/settings/split-tunneling/InfoDialog.tsx`

#### Scenario: NYM-VPN-SCE-01010 — Dialog opened on Linux
- **WHEN** `isOpen('split-tunneling-info')` is true and the OS is `linux`
- **THEN** the dialog shows `split-tunneling.info-dialog.description-linux` with dot indicators

#### Scenario: NYM-VPN-SCE-01011 — Dialog opened on Windows
- **WHEN** `isOpen('split-tunneling-info')` is true and the OS is `windows`
- **THEN** the dialog shows `split-tunneling.info-dialog.description-windows` with block and shield icons

#### Scenario: NYM-VPN-SCE-01012 — Dialog dismissed
- **WHEN** the user presses the "got it" button
- **THEN** `close('split-tunneling-info')` is called on the dialog context
