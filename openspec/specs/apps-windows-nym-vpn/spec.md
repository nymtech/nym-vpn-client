# nym-vpn-windows

## Purpose

The `nym-vpn-windows` domain contains the Windows kernel-mode components of the Nym VPN client, chiefly the `nymvpn-split-tunnel` non-PnP KMDF driver (a fork of the Mullvad split tunnel driver) plus its manual test console, traffic leak tests, signed driver binaries, and the Visual Studio solutions for the shared `winfw`/`libshared` helper libraries. The driver exposes a single control device, `\Device\NYMVPNSPLITTUNNEL` (symbolic link `\Global??\NYMVPNSPLITTUNNEL`), which a user-mode agent — in this repository `nym-vpn-core/crates/nym-split-tunnel/src/windows/driver.rs` — drives through a fixed set of `IOCTL_ST_*` codes. The driver tracks every process in the system, marks processes whose image path appears in the configured exclusion list (and their descendants) as split, and uses Windows Filtering Platform callouts to redirect their socket binds and TCP connects away from the tunnel interface, permit their non-tunnel traffic, and block any of their traffic still inside the tunnel. Splitting-status changes are reported back to user mode through an inverted-call event queue.

## Requirements

### Requirement: NYM-VPN-REQ-00218 — Driver load creates one exclusive control device with three IOCTL queues
The system SHALL, in `DriverEntry`, create a non-PnP WDF driver and a single exclusive control device named `\Device\NYMVPNSPLITTUNNEL` with symbolic link `\Global??\NYMVPNSPLITTUNNEL`, protected by the `SDDL_DEVOBJ_SYS_ALL_ADM_ALL` security descriptor, and SHALL initialise the device context with state `ST_DRIVER_STATE_STARTED`. The default IOCTL queue SHALL reject any request whose input or output buffer exceeds 100,000,000 bytes with `STATUS_INVALID_PARAMETER`, SHALL service `IOCTL_ST_GET_STATE` inline in every state, SHALL forward `IOCTL_ST_DEQUEUE_EVENT` to a parallel queue, and SHALL forward every other IOCTL to a sequential queue.
- **Implementation**: `DriverEntry::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/driverentry.cpp`
- **Implementation**: `StCreateDevice::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/driverentry.cpp`
- **Implementation**: `IoControlRequiresParallelProcessing::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/driverentry.cpp`
- **Implementation**: `DRIVER_STATE_MGMT::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/devicecontext.h`

#### Scenario: NYM-VPN-SCE-00750 — Driver loads successfully
- **WHEN** the driver image is loaded and `DriverEntry` completes
- **THEN** exactly one control device exists at `\Device\NYMVPNSPLITTUNNEL`, `\Global??\NYMVPNSPLITTUNNEL` links to it, and `IOCTL_ST_GET_STATE` returns `ST_DRIVER_STATE_STARTED` (1) as a `SIZE_T`

#### Scenario: NYM-VPN-SCE-00751 — Oversized request buffer
- **WHEN** any IOCTL is issued with an input or output buffer larger than 100 MB
- **THEN** the request completes with `STATUS_INVALID_PARAMETER` before any handler runs

#### Scenario: NYM-VPN-SCE-00752 — State query is always serviced
- **WHEN** `IOCTL_ST_GET_STATE` is issued with an output buffer of at least `sizeof(SIZE_T)` while the driver is in any state, including `ST_DRIVER_STATE_ZOMBIE`
- **THEN** the current `ST_DRIVER_STATE` value is written and the request completes with `STATUS_SUCCESS` and `sizeof(SIZE_T)` bytes of information

#### Scenario: NYM-VPN-SCE-00753 — Event dequeue uses the parallel queue
- **WHEN** `IOCTL_ST_DEQUEUE_EVENT` and `IOCTL_ST_SET_CONFIGURATION` are issued concurrently
- **THEN** the dequeue request is serviced on the parallel queue and may remain pended while the configuration request proceeds on the sequential queue

### Requirement: NYM-VPN-REQ-00219 — IOCTLs are admitted according to the driver state machine
The system SHALL dispatch serialized IOCTLs according to the current `ST_DRIVER_STATE`: in `STARTED` only `IOCTL_ST_INITIALIZE`; in `INITIALIZED` only `IOCTL_ST_REGISTER_PROCESSES`; in `READY` and `ENGAGED` only `IOCTL_ST_REGISTER_IP_ADDRESSES`, `IOCTL_ST_GET_IP_ADDRESSES`, `IOCTL_ST_SET_CONFIGURATION`, `IOCTL_ST_GET_CONFIGURATION`, `IOCTL_ST_CLEAR_CONFIGURATION` and `IOCTL_ST_QUERY_PROCESS`. `IOCTL_ST_RESET` SHALL be accepted in every state. In `ZOMBIE` every serialized IOCTL other than reset SHALL complete with `STATUS_CANCELLED`, and any IOCTL not valid for the current state SHALL complete with `STATUS_INVALID_DEVICE_REQUEST`. `IOCTL_ST_DEQUEUE_EVENT` SHALL be accepted only while the state is between `INITIALIZED` and `ENGAGED` inclusive, evaluated under the state lock.
- **Implementation**: `StEvtIoDeviceControlParallelInner::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/driverentry.cpp`

#### Scenario: NYM-VPN-SCE-00754 — Configuration sent before processes are registered
- **WHEN** `IOCTL_ST_SET_CONFIGURATION` is issued while the state is `ST_DRIVER_STATE_INITIALIZED`
- **THEN** the request completes with `STATUS_INVALID_DEVICE_REQUEST` and the state is unchanged

#### Scenario: NYM-VPN-SCE-00755 — Request in zombie state
- **WHEN** `IOCTL_ST_REGISTER_IP_ADDRESSES` is issued while the state is `ST_DRIVER_STATE_ZOMBIE`
- **THEN** the request completes with `STATUS_CANCELLED`

#### Scenario: NYM-VPN-SCE-00756 — Event dequeue before initialisation
- **WHEN** `IOCTL_ST_DEQUEUE_EVENT` is issued while the state is `ST_DRIVER_STATE_STARTED`
- **THEN** the request completes with `STATUS_INVALID_DEVICE_REQUEST`

### Requirement: NYM-VPN-REQ-00220 — Initialisation brings up all subsystems atomically
The system SHALL, on `IOCTL_ST_INITIALIZE`, initialise in order the eventing subsystem, the process event broker, the registered-image set, the process registry (non-paged, guarded by a spin lock), the firewall subsystem (dynamic WFP session, sublayer/provider objects and callout registrations in the ALE bind-redirect, connect-redirect, auth-connect and auth-recv-accept layers for IPv4 and IPv6) and the process management subsystem (which registers a process-creation notify routine and starts a worker thread). On success the state SHALL become `ST_DRIVER_STATE_INITIALIZED`; on any failure the subsystems already initialised SHALL be torn down in reverse order and the failing `NTSTATUS` returned with the state left at `STARTED`.
- **Implementation**: `Initialize::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `InitializeProcessRegistryMgmt::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `Initialize::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `RegisterCallouts::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `Initialize::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmon/procmon.cpp`

#### Scenario: NYM-VPN-SCE-00757 — Successful initialisation
- **WHEN** `IOCTL_ST_INITIALIZE` is issued in state `STARTED` and every subsystem initialises
- **THEN** the request completes with `STATUS_SUCCESS`, `IOCTL_ST_GET_STATE` reports `ST_DRIVER_STATE_INITIALIZED` (2), and process create/exit notifications are being queued but not yet dispatched

#### Scenario: NYM-VPN-SCE-00758 — Firewall subsystem fails to initialise
- **WHEN** WFP session creation or callout registration fails during `IOCTL_ST_INITIALIZE`
- **THEN** the process registry, registered-image set, process broker and eventing subsystem are torn down, the request completes with the failing status, and the state remains `ST_DRIVER_STATE_STARTED`

### Requirement: NYM-VPN-REQ-00221 — Process registration validates the snapshot and activates live tracking
The system SHALL, on `IOCTL_ST_REGISTER_PROCESSES`, validate the input buffer as an `ST_PROCESS_DISCOVERY_HEADER` whose `TotalLength` equals the buffer length, whose entry array fits inside the buffer, and whose every `ImageNameOffset`/`ImageNameLength` range lies within the trailing string region, rejecting anything else with `STATUS_INVALID_PARAMETER`. Each entry SHALL be inserted into the process registry keyed by PID with its parent PID, its image name converted to lower case, and split status `ST_PROCESS_SPLIT_STATUS_OFF`. If any insertion fails the registry SHALL be reset and the failing status returned. On success the state SHALL become `ST_DRIVER_STATE_READY` and dispatching of queued process events SHALL be enabled.
- **Implementation**: `RegisterProcesses::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `ValidateUserBufferProcesses::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/validation.cpp`
- **Implementation**: `ValidateBufferRange::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/util.cpp`
- **Implementation**: `InitializeEntry::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/containers/procregistry.cpp`
- **Implementation**: `AddEntry::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/containers/procregistry.cpp`
- **Implementation**: `Activate::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmgmt/procmgmt.cpp`
- **Implementation**: `EnableDispatching::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmon/procmon.cpp`

#### Scenario: NYM-VPN-SCE-00759 — Header length disagrees with buffer
- **WHEN** the `TotalLength` field of the header differs from the actual input buffer length
- **THEN** the request completes with `STATUS_INVALID_PARAMETER` and no entries are added

#### Scenario: NYM-VPN-SCE-00760 — Image name range escapes the buffer
- **WHEN** an entry's `ImageNameOffset + ImageNameLength` extends past the end of the buffer
- **THEN** the request completes with `STATUS_INVALID_PARAMETER`

#### Scenario: NYM-VPN-SCE-00761 — Valid snapshot registered
- **WHEN** a well-formed snapshot is supplied while the state is `INITIALIZED`
- **THEN** every process is stored with a lower-case device-path image name and split status off, the state becomes `ST_DRIVER_STATE_READY` (3), and process events that were queued since initialisation are dispatched to the worker thread

#### Scenario: NYM-VPN-SCE-00762 — Entry with empty image name
- **WHEN** an entry has `ImageNameLength` of 0
- **THEN** the process is registered with a null image name and the request still succeeds

### Requirement: NYM-VPN-REQ-00222 — Configuration is validated, lower-cased and applied with per-entry flags
The system SHALL, on `IOCTL_ST_SET_CONFIGURATION`, validate the buffer as an `ST_CONFIGURATION_HEADER` using the same layout rules as process registration, SHALL reject a header with `NumEntries == 0` with `STATUS_INVALID_PARAMETER`, and SHALL build a new registered-image set in which each image path is stored in lower case together with its `Flags` (`ST_CONFIGURATION_ENTRY_FLAG_EXCLUDE` = 0 or `ST_CONFIGURATION_ENTRY_FLAG_HYBRID` = 1), silently ignoring a path that case-insensitively duplicates an earlier one. In state `READY` the new set SHALL replace the old one and, if a tunnel address is registered, the driver SHALL enter `ENGAGED`; in state `ENGAGED` the process registry SHALL be re-synchronised with forced ALE reauthorisation. If entering the engaged state or re-synchronising fails, the previous configuration SHALL be restored and the new set discarded. `IOCTL_ST_GET_CONFIGURATION` SHALL return the required byte length when given an output buffer of exactly `sizeof(SIZE_T)`, SHALL fail with `STATUS_BUFFER_TOO_SMALL` for any other undersized buffer, and otherwise SHALL serialise the current set in the same header/entry/string layout including each entry's flags. `IOCTL_ST_CLEAR_CONFIGURATION` SHALL leave the engaged state if active and then empty the set.
- **Implementation**: `SetConfigurationPrepare::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `SetConfiguration::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `RegisterConfigurationAtReady::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `RegisterConfigurationAtEngaged::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `GetConfigurationComplete::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `GetConfigurationSerialize::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `ClearConfiguration::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `ValidateUserBufferConfiguration::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/validation.cpp`
- **Implementation**: `AddEntry::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/containers/registeredimage.cpp`
- **Implementation**: `REGISTERED_IMAGE_ENTRY::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/containers/registeredimage.h`

#### Scenario: NYM-VPN-SCE-00763 — Empty configuration rejected
- **WHEN** a configuration buffer with `NumEntries` of 0 is supplied
- **THEN** the request completes with `STATUS_INVALID_PARAMETER` and the existing configuration is unchanged

#### Scenario: NYM-VPN-SCE-00764 — Duplicate paths differing only in case
- **WHEN** the configuration lists `\Device\HarddiskVolume3\Apps\Foo.exe` and `\device\harddiskvolume3\apps\foo.exe`
- **THEN** a single lower-case entry is stored and `IOCTL_ST_GET_CONFIGURATION` reports one entry

#### Scenario: NYM-VPN-SCE-00765 — Configuration set while VPN is inactive
- **WHEN** `IOCTL_ST_SET_CONFIGURATION` is issued in state `READY` and both registered tunnel addresses are all-zero
- **THEN** the set is stored, no WFP filters are added, and the state remains `ST_DRIVER_STATE_READY`

#### Scenario: NYM-VPN-SCE-00766 — Length probe for configuration readback
- **WHEN** `IOCTL_ST_GET_CONFIGURATION` is issued with an output buffer of exactly `sizeof(SIZE_T)` bytes
- **THEN** the request completes with `STATUS_SUCCESS`, `sizeof(SIZE_T)` bytes of information, and the buffer holds the byte length required for the full configuration

#### Scenario: NYM-VPN-SCE-00767 — Clearing configuration while engaged
- **WHEN** `IOCTL_ST_CLEAR_CONFIGURATION` is issued in state `ENGAGED`
- **THEN** all splitting filters are removed, every split process receives a stop-splitting event, the set is emptied, and the state becomes `ST_DRIVER_STATE_READY`

### Requirement: NYM-VPN-REQ-00223 — IP address registration drives the engaged state transitions
The system SHALL, on `IOCTL_ST_REGISTER_IP_ADDRESSES`, require an input buffer of exactly `sizeof(ST_IP_ADDRESSES)` (tunnel IPv4, internet IPv4, tunnel IPv6, internet IPv6) and otherwise fail with `STATUS_INVALID_PARAMETER`. The VPN SHALL be considered active when either tunnel address is non-zero. In state `READY` the addresses SHALL be stored, and the driver SHALL additionally enter `ENGAGED` when a non-empty configuration exists and the VPN is active. In state `ENGAGED` the driver SHALL return to `READY` when the VPN becomes inactive, and otherwise SHALL rewrite all address-dependent WFP filters inside one transaction before storing the new addresses; if that rewrite fails the old addresses and filters SHALL remain in effect. `IOCTL_ST_GET_IP_ADDRESSES` SHALL return the stored struct verbatim.
- **Implementation**: `RegisterIpAddresses::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `RegisterIpAddressesAtReady::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `RegisterIpAddressesAtEngaged::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `VpnActive::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `EnterEngagedState::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `LeaveEngagedState::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `GetIpAddressesComplete::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `RegisterUpdatedIpAddresses::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `ValidTunnelIpv4Address::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ipaddr.cpp`
- **Implementation**: `ValidTunnelIpv6Address::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ipaddr.cpp`

#### Scenario: NYM-VPN-SCE-00768 — Wrong buffer size
- **WHEN** the input buffer is larger or smaller than `sizeof(ST_IP_ADDRESSES)`
- **THEN** the request completes with `STATUS_INVALID_PARAMETER` and stored addresses are unchanged

#### Scenario: NYM-VPN-SCE-00769 — Tunnel comes up with a configuration present
- **WHEN** the state is `READY`, the configuration is non-empty, and addresses with a non-zero tunnel IPv4 are registered
- **THEN** splitting filters are installed, the process registry is synchronised, start-splitting events are emitted for matching processes, and the state becomes `ST_DRIVER_STATE_ENGAGED` (4)

#### Scenario: NYM-VPN-SCE-00770 — Tunnel goes down while engaged
- **WHEN** the state is `ENGAGED` and addresses with all-zero tunnel IPv4 and tunnel IPv6 are registered
- **THEN** all splitting filters are removed, every split process receives a stop-splitting event with reason `ST_SPLITTING_REASON_BY_CONFIG`, the addresses are stored, and the state becomes `ST_DRIVER_STATE_READY`

#### Scenario: NYM-VPN-SCE-00771 — Addresses change while engaged
- **WHEN** the state is `ENGAGED` and new addresses with a still-active tunnel are registered
- **THEN** the generic and per-app filters are re-registered for the new addresses in a single transaction and the state remains `ENGAGED`

### Requirement: NYM-VPN-REQ-00224 — The splitting mode is derived from which addresses are available
The system SHALL classify the registered addresses into one of nine `SPLITTING_MODE` values based solely on which of internet IPv4, tunnel IPv4, internet IPv6 and tunnel IPv6 are non-zero, and SHALL return `STATUS_INVALID_DISPOSITION` for any other combination, which causes enabling splitting to fail. For each mode the firewall SHALL install only the corresponding subset of bind-redirect, connect-redirect, permit-non-tunnel and block-tunnel filters per address family, and per-app tunnel-block filters SHALL use only the tunnel addresses valid for that mode.
- **Implementation**: `DetermineSplittingMode::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/mode.cpp`
- **Implementation**: `EnableSplitting::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `DisableSplitting::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `ACTIVE_FILTERS::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/context.h`
- **Implementation**: `IP_ADDRESSES_MGMT::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/context.h`

#### Scenario: NYM-VPN-SCE-00772 — Dual-stack tunnel and internet
- **WHEN** all four addresses are non-zero
- **THEN** mode `MODE_1` is selected and bind-redirect, connect-redirect, permit-non-tunnel and block-tunnel filters are installed for both IPv4 and IPv6

#### Scenario: NYM-VPN-SCE-00773 — IPv4-only environment
- **WHEN** internet IPv4 and tunnel IPv4 are non-zero and both IPv6 addresses are zero
- **THEN** mode `MODE_2` is selected and only IPv4 filters are installed

#### Scenario: NYM-VPN-SCE-00774 — IPv6 internet without IPv6 tunnel
- **WHEN** internet IPv4, tunnel IPv4 and internet IPv6 are non-zero and tunnel IPv6 is zero
- **THEN** mode `MODE_3` is selected, IPv4 traffic is excluded, and non-tunnel IPv6 traffic is permitted for split apps

#### Scenario: NYM-VPN-SCE-00775 — Unsupported address combination
- **WHEN** only tunnel IPv4 is non-zero
- **THEN** `DetermineSplittingMode` returns `STATUS_INVALID_DISPOSITION`, `EnableSplitting` fails, and the driver does not enter the engaged state

### Requirement: NYM-VPN-REQ-00225 — Process registry synchronisation applies configuration and inheritance transactionally
The system SHALL, whenever it enters the engaged state or the configuration changes while engaged, compute a target split status for every registered process: `ST_PROCESS_SPLIT_STATUS_ON_BY_CONFIG` or `ST_PROCESS_SPLIT_STATUS_HYBRID_BY_CONFIG` when the lower-case image name is in the configuration (hybrid when the entry carries `ST_CONFIGURATION_ENTRY_FLAG_HYBRID`), `ST_PROCESS_SPLIT_STATUS_ON_BY_INHERITANCE` when any ancestor's target is split or when the process is an orphan (`ParentProcessId == 0`) that was already split by inheritance, and `ST_PROCESS_SPLIT_STATUS_OFF` otherwise. All resulting per-app WFP filter additions and removals SHALL be performed inside one firewall transaction; if any step fails the transaction SHALL be aborted, no settings or events SHALL change, and `STATUS_UNSUCCESSFUL` (or the transaction error) SHALL be returned. After a successful commit each process whose status crossed the split/not-split boundary SHALL produce a start- or stop-splitting event with reason `ST_SPLITTING_REASON_BY_CONFIG`. Hybrid processes SHALL never hold firewall state.
- **Implementation**: `SyncProcessRegistry::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `UpdateTargetSplitSetting::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `PropagateApplyTargetSettings::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `ApplyFinalizeTargetSettings::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `RealizeAnnounceSettingsChange::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `ClearRealizeAnnounceSettingsChange::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `GetParentEntry::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/containers/procregistry.cpp`
- **Implementation**: `GetEntryFlagsExact::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/containers/registeredimage.cpp`
- **Implementation**: `SplittingEnabled::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/util.cpp`
- **Implementation**: `HybridEnabled::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/util.cpp`
- **Implementation**: `PROCESS_REGISTRY_ENTRY::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/containers/procregistry.h`
- **Implementation**: `TransactionBegin::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `TransactionCommit::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `TransactionAbort::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`

#### Scenario: NYM-VPN-SCE-00776 — Child of an excluded process
- **WHEN** `cmd.exe` is not in the configuration but its parent `foo.exe` is configured with the exclude flag
- **THEN** after synchronisation `cmd.exe` has status `ST_PROCESS_SPLIT_STATUS_ON_BY_INHERITANCE`, a per-app tunnel-block filter exists for its image, and a start-splitting event is emitted for its PID

#### Scenario: NYM-VPN-SCE-00777 — Hybrid entry
- **WHEN** a process's image is configured with `ST_CONFIGURATION_ENTRY_FLAG_HYBRID`
- **THEN** its status becomes `ST_PROCESS_SPLIT_STATUS_HYBRID_BY_CONFIG`, no per-app block filter is registered, and no start-splitting event is emitted

#### Scenario: NYM-VPN-SCE-00778 — Process removed from configuration while engaged
- **WHEN** a new configuration omits an image that was previously split by config
- **THEN** its per-app block filter is removed in the transaction, its status becomes `OFF`, and a stop-splitting event with reason `ST_SPLITTING_REASON_BY_CONFIG` is emitted

#### Scenario: NYM-VPN-SCE-00779 — Firewall transaction fails
- **WHEN** committing the firewall transaction returns an error during synchronisation
- **THEN** the transaction is aborted, every process keeps its previous settings, no events are emitted, and the IOCTL that triggered synchronisation fails and restores the previous configuration

### Requirement: NYM-VPN-REQ-00226 — Live process arrival and departure keep the registry and firewall current
The system SHALL receive process create and exit notifications through `PsSetCreateProcessNotifyRoutineEx`, SHALL resolve each arriving process's image to its device path (`\Device\HarddiskVolumeN\...`), and SHALL queue a self-contained record to a dedicated system thread, dropping the event with a debug message when the image name cannot be resolved or memory cannot be allocated. Under the state lock, an arriving process SHALL be added to the registry with lower-case image name; while engaged it SHALL be evaluated immediately — split by config (reason `BY_CONFIG | PROCESS_ARRIVING`) or by a split parent (reason `BY_INHERITANCE | PROCESS_ARRIVING`) — and a start-splitting event emitted. A PID already present SHALL be tolerated silently when parent PID and image name match, and otherwise SHALL produce an `ST_EVENT_ID_ERROR_MESSAGE` event (plus an `ST_EVENT_ID_ERROR_START_SPLITTING_PROCESS` event if the process would have been split). A departing process that holds firewall state SHALL have its per-app filters removed in a transaction, emitting a stop-splitting event (reason `PROCESS_DEPARTING`) on success or an error-stop-splitting event on failure; a departing split process without firewall state SHALL emit only the stop event; an unknown PID SHALL be ignored. Deleting an entry SHALL set `ParentProcessId` to 0 on all its children. After handling, the event SHALL be published to broker subscribers.
- **Implementation**: `SystemProcessEvent::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmon/procmon.cpp`
- **Implementation**: `DispatchWorker::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmon/procmon.cpp`
- **Implementation**: `GetDevicePathImageName::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/util.cpp`
- **Implementation**: `ProcessEventSink::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmgmt/procmgmt.cpp`
- **Implementation**: `HandleProcessArriving::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmgmt/procmgmt.cpp`
- **Implementation**: `EvaluateSplitting::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmgmt/procmgmt.cpp`
- **Implementation**: `ValidateCollision::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmgmt/procmgmt.cpp`
- **Implementation**: `HandleProcessDeparting::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmgmt/procmgmt.cpp`
- **Implementation**: `UpdateFirewallDepartingProcess::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmgmt/procmgmt.cpp`
- **Implementation**: `DeleteEntry::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/containers/procregistry.cpp`
- **Implementation**: `ClearDepartingParentLink::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/containers/procregistry.cpp`
- **Implementation**: `Publish::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procbroker/procbroker.cpp`
- **Implementation**: `Subscribe::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procbroker/procbroker.cpp`

#### Scenario: NYM-VPN-SCE-00780 — Excluded application launched while engaged
- **WHEN** a process whose lower-case device path is in the configuration starts while the state is `ENGAGED`
- **THEN** it is registered with status `ON_BY_CONFIG` and an `ST_EVENT_ID_START_SPLITTING_PROCESS` event is emitted with reason `ST_SPLITTING_REASON_BY_CONFIG | ST_SPLITTING_REASON_PROCESS_ARRIVING` (6)

#### Scenario: NYM-VPN-SCE-00781 — Process starts while not engaged
- **WHEN** a process starts while the state is `READY`
- **THEN** it is registered with status `OFF` and no splitting event is emitted

#### Scenario: NYM-VPN-SCE-00782 — Snapshot and live event describe the same PID
- **WHEN** a process present in the registered snapshot also arrives via a queued create notification with the same parent PID and image name
- **THEN** the duplicate is discarded without any event

#### Scenario: NYM-VPN-SCE-00783 — Split process exits
- **WHEN** a process with per-app block filters exits
- **THEN** its filters are removed in a firewall transaction, an `ST_EVENT_ID_STOP_SPLITTING_PROCESS` event with reason `ST_SPLITTING_REASON_PROCESS_DEPARTING` (8) is emitted, the entry is deleted, and any child entries have their parent PID cleared to 0

### Requirement: NYM-VPN-REQ-00227 — Events are delivered to user mode through a bounded inverted-call queue
The system SHALL deliver `ST_EVENT_HEADER`-framed events (`EventId`, `EventSize`, payload) to user mode via `IOCTL_ST_DEQUEUE_EVENT`. When an event is emitted and a request is pended, the driver SHALL complete the oldest pended request whose output buffer is large enough, completing any encountered request with an undersized buffer with the buffer-retrieval error; when no suitable request is pended the event SHALL be queued, discarding the oldest queued events so that no more than 100 remain. A dequeue request SHALL complete immediately with the oldest queued event, or be pended when the queue is empty; if the request's buffer is too small for the head event the request SHALL fail and the event SHALL be returned to the head of the queue. On teardown all queued events SHALL be discarded and all pended requests completed with `STATUS_CANCELLED`.
- **Implementation**: `Emit::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/eventing/eventing.cpp`
- **Implementation**: `CollectOne::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/eventing/eventing.cpp`
- **Implementation**: `EnqueueEvent::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/eventing/eventing.cpp`
- **Implementation**: `TearDown::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/eventing/eventing.cpp`
- **Implementation**: `BuildStartSplittingEvent::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/eventing/builder.cpp`
- **Implementation**: `BuildStopSplittingEvent::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/eventing/builder.cpp`
- **Implementation**: `BuildErrorMessageEvent::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/eventing/builder.cpp`
- **Implementation**: `RAW_EVENT::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/eventing/eventing.h`

#### Scenario: NYM-VPN-SCE-00784 — Agent is waiting when an event fires
- **WHEN** a dequeue request is pended with a sufficiently large buffer and a start-splitting event is emitted
- **THEN** the request completes with `STATUS_SUCCESS`, the information count equals the header plus payload size, and the buffer holds `EventId = ST_EVENT_ID_START_SPLITTING_PROCESS`, the PID, reason, image name length and image name

#### Scenario: NYM-VPN-SCE-00785 — No agent request pending
- **WHEN** 101 events are emitted with no dequeue request outstanding
- **THEN** the oldest event is discarded and the next dequeue returns the second-oldest event

#### Scenario: NYM-VPN-SCE-00786 — Agent buffer too small
- **WHEN** a dequeue request arrives with an output buffer smaller than the head event
- **THEN** the request fails with the buffer-retrieval status and the event remains at the head of the queue for the next request

#### Scenario: NYM-VPN-SCE-00787 — Reset with pended dequeue
- **WHEN** `IOCTL_ST_RESET` tears down the eventing subsystem while a dequeue request is pended
- **THEN** the pended request completes with `STATUS_CANCELLED`

### Requirement: NYM-VPN-REQ-00228 — WFP callouts redirect, permit or block traffic according to the process verdict
The system SHALL answer every callout with a verdict from the process registry: `DO_SPLIT` for `ON_BY_CONFIG`/`ON_BY_INHERITANCE`, `BYPASS` for `HYBRID_BY_CONFIG`, `DONT_SPLIT` for a known non-split process, and `UNKNOWN` for an unregistered PID. In the ALE bind-redirect layers (non-TCP) a `DO_SPLIT` bind to the unspecified address or the tunnel address SHALL be rewritten to the internet address of the same family and soft-permitted; in the ALE connect-redirect layers (TCP) a `DO_SPLIT` connection SHALL have its local address rewritten to the internet address when the local address equals the tunnel address or the remote address is not a loopback, link-local, private, site-local, ULA or non-global multicast address, and for IPv4 additionally not the limited broadcast address `255.255.255.255`. A `BYPASS` verdict SHALL soft-permit without rewriting. An `UNKNOWN` verdict in a redirect layer SHALL pend the classification, re-authorising it when that PID's arrival is published and, when the PID departs or the record exceeds a 10-second lifetime, completing it with a hard permit using the original, unmodified bind/connect data (a loopback-address rewrite is applied only if the request could not be pended in the first place). In the ALE auth-connect and auth-recv-accept layers the permit callout SHALL soft-permit `DO_SPLIT` and `BYPASS` traffic, and the block callout, attached to per-app tunnel filters, SHALL hard-block `DO_SPLIT` and `UNKNOWN` traffic. Callouts SHALL leave classifications alone when the write right has already been revoked or no PID metadata is present, and SHALL not re-redirect a request whose history already carries the driver's own filter id.
- **Implementation**: `CallbackQueryProcess::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `LocalAddress::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/callouts.cpp`
- **Implementation**: `IsAleReauthorize::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/callouts.cpp`
- **Implementation**: `RegisterCalloutClassifyBindTx::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/callouts.cpp`
- **Implementation**: `RegisterCalloutClassifyConnectTx::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/callouts.cpp`
- **Implementation**: `RegisterCalloutPermitSplitAppsTx::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/callouts.cpp`
- **Implementation**: `RegisterCalloutBlockSplitAppsTx::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/callouts.cpp`
- **Implementation**: `ClassificationApplySoftPermit::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/classify.cpp`
- **Implementation**: `ClassificationApplyHardBlock::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/classify.cpp`
- **Implementation**: `HandleProcessEvent::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/pending.cpp`
- **Implementation**: `FailPendedRequest::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/pending.cpp`
- **Implementation**: `PENDED_CLASSIFICATION::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/pending.cpp`
- **Implementation**: `RegisterAppBecomingSplitTx::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `RegisterAppBecomingUnsplitTx::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `LogBindRedirect::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/logging.cpp`

#### Scenario: NYM-VPN-SCE-00788 — Excluded app binds a UDP socket to any address
- **WHEN** a `DO_SPLIT` process binds a UDP socket to `0.0.0.0`
- **THEN** the bind is rewritten to the registered internet IPv4 address and soft-permitted

#### Scenario: NYM-VPN-SCE-00789 — Excluded app connects to a LAN host
- **WHEN** a `DO_SPLIT` process opens a TCP connection from a non-tunnel local address to `192.168.1.10`
- **THEN** the connection is left unmodified because the remote address is private and the local address is not the tunnel address

#### Scenario: NYM-VPN-SCE-00790 — Excluded app has a pre-existing tunnel connection
- **WHEN** a `DO_SPLIT` process's existing connection with the tunnel address as local address is re-authorised in an ALE auth layer
- **THEN** the block callout applies a hard block, terminating the connection

#### Scenario: NYM-VPN-SCE-00791 — Unregistered process binds before it is tracked
- **WHEN** a process not yet in the registry binds a socket
- **THEN** the classification is pended; if the process's arrival is published within 10 seconds the bind is re-authorised, otherwise or on departure it is completed with a hard permit using the original, unmodified local address

#### Scenario: NYM-VPN-SCE-00792 — Hybrid app traffic
- **WHEN** a `BYPASS` process binds or connects
- **THEN** no address is rewritten, the redirect layers soft-permit, the permit callout soft-permits in the auth layers, and the block callout does not block

### Requirement: NYM-VPN-REQ-00229 — Process queries report split status and reset returns the driver to its loaded state
The system SHALL, on `IOCTL_ST_QUERY_PROCESS`, require an input buffer of at least `sizeof(ST_QUERY_PROCESS)` (else the buffer-retrieval status) and of exactly `sizeof(ST_QUERY_PROCESS)` (else `STATUS_INVALID_BUFFER_SIZE`), SHALL fail with `STATUS_INVALID_HANDLE` for an unregistered PID and with `STATUS_BUFFER_TOO_SMALL` when the output cannot hold the response plus image name, and otherwise SHALL return the PID, parent PID, `Split` (TRUE only for `ON_BY_CONFIG` or `ON_BY_INHERITANCE`; FALSE for hybrid) and the lower-case image name. `IOCTL_ST_RESET` SHALL succeed as a no-op in `STARTED`, fail with `STATUS_CANCELLED` in `ZOMBIE`, and otherwise leave the engaged state if active, tear down process management, firewall, addresses, registries, broker and eventing in reverse order and return to `STARTED`; if WFP filters or callouts cannot be unregistered the state SHALL become `ST_DRIVER_STATE_ZOMBIE` and the error returned. On driver unload in any state other than `STARTED` the driver SHALL attempt a reset and SHALL bugcheck if it fails.
- **Implementation**: `QueryProcessComplete::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `Reset::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `ResetInner::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/ioctl.cpp`
- **Implementation**: `TearDown::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `ResetClientCallbacks::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/firewall/firewall.cpp`
- **Implementation**: `TearDown::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/procmon/procmon.cpp`
- **Implementation**: `StEvtDriverUnload::nym-vpn-windows/split-tunnel-driver/nymvpn-split-tunnel/driverentry.cpp`

#### Scenario: NYM-VPN-SCE-00793 — Query for an unknown PID
- **WHEN** `IOCTL_ST_QUERY_PROCESS` names a PID not in the registry
- **THEN** the request completes with `STATUS_INVALID_HANDLE`

#### Scenario: NYM-VPN-SCE-00794 — Query for a hybrid process
- **WHEN** `IOCTL_ST_QUERY_PROCESS` names a process with status `ST_PROCESS_SPLIT_STATUS_HYBRID_BY_CONFIG`
- **THEN** the response has `Split = FALSE` and carries the process's lower-case device-path image name

#### Scenario: NYM-VPN-SCE-00795 — Reset while engaged
- **WHEN** `IOCTL_ST_RESET` is issued in state `ENGAGED`
- **THEN** splitting filters are removed, stop-splitting events are emitted, the process notify routine is deregistered, the worker thread exits, the WFP session is destroyed, callouts are unregistered, and the state returns to `ST_DRIVER_STATE_STARTED`

#### Scenario: NYM-VPN-SCE-00796 — Callouts cannot be unregistered
- **WHEN** `FwpsCalloutUnregisterByKey0` fails during reset
- **THEN** the firewall context is left in place with callbacks neutralised, the request fails with the WFP status, and the state becomes `ST_DRIVER_STATE_ZOMBIE` (5)

### Requirement: NYM-VPN-REQ-00445 — The driver's Windows service is provisioned as a kernel driver colocated with the executable, and uninstall tolerates absence
On Windows, `install_driver_service` SHALL do nothing and return success if a service named `nymvpn-split-tunnel` can already be opened for `QUERY_STATUS`; otherwise it SHALL locate `nymvpn-split-tunnel.sys` in the same directory as the running executable, fail with a descriptive error if that file does not exist, and create the service via the Service Control Manager with `ServiceType::KERNEL_DRIVER`, `ServiceStartType::OnDemand`, `ServiceErrorControl::Normal`, no launch arguments or dependencies, and no explicit account (so it runs as `LocalSystem`). `uninstall_driver_service` SHALL first attempt to stop the driver service, then SHALL treat a service that cannot be opened (i.e. does not exist) as success, and otherwise SHALL delete it.
- **Implementation**: `install_driver_service::nym-vpn-core/crates/nym-split-tunnel/src/windows/service.rs`
- **Implementation**: `uninstall_driver_service::nym-vpn-core/crates/nym-split-tunnel/src/windows/service.rs`

#### Scenario: NYM-VPN-SCE-01492 — Service already installed
- **WHEN** `install_driver_service` is called and a service named `nymvpn-split-tunnel` already exists
- **THEN** no new service is created and the call returns success immediately

#### Scenario: NYM-VPN-SCE-01493 — Driver file missing next to the executable
- **WHEN** `install_driver_service` is called and no `nymvpn-split-tunnel.sys` file exists next to the current executable
- **THEN** the call fails with an error naming the expected path and no service is created

#### Scenario: NYM-VPN-SCE-01494 — Uninstalling a service that was never installed
- **WHEN** `uninstall_driver_service` is called and no `nymvpn-split-tunnel` service exists
- **THEN** the call returns success without error

### Requirement: NYM-VPN-REQ-00446 — Starting and stopping the driver service poll for the target SCM state and tolerate an already-satisfied state
`start_driver_service` SHALL open the `nymvpn-split-tunnel` service and call `start` on it, SHALL treat a `ERROR_SERVICE_ALREADY_RUNNING` failure from `start` as success, and otherwise SHALL poll the service status every 250ms for up to 8 seconds waiting for state `Running`, failing with a timeout error if that deadline elapses. `stop_driver_service` SHALL call `stop` on the service (ignoring its result) and then poll the same way for state `Stopped`.
- **Implementation**: `start_driver_service::nym-vpn-core/crates/nym-split-tunnel/src/windows/service.rs`
- **Implementation**: `stop_driver_service::nym-vpn-core/crates/nym-split-tunnel/src/windows/service.rs`
- **Implementation**: `connect_to_service::nym-vpn-core/crates/nym-split-tunnel/src/windows/service.rs`
- **Implementation**: `wait_for_status::nym-vpn-core/crates/nym-split-tunnel/src/windows/service.rs`

#### Scenario: NYM-VPN-SCE-01495 — Service is already running
- **WHEN** `start_driver_service` calls `start` and the SCM reports `ERROR_SERVICE_ALREADY_RUNNING`
- **THEN** the call returns success without polling for status

#### Scenario: NYM-VPN-SCE-01496 — Service never reaches the target state
- **WHEN** the service status has not reached the target state after 8 seconds of polling every 250ms
- **THEN** `start_driver_service` or `stop_driver_service` fails with a status timeout error

### Requirement: NYM-VPN-REQ-00447 — The user-mode request thread starts the driver service and initializes the device on startup, rolling back the service on failure
The split-tunnel request thread's startup routine SHALL first call `start_driver_service` and then open and initialize a `DeviceHandle`; if either step fails, it SHALL stop the driver service again before reporting the error to the caller that spawned the thread. Opening a `DeviceHandle` SHALL open the driver's symbolic device path, query the driver state, reset the driver if that state is not `Started`, then issue `IOCTL_ST_INITIALIZE` followed by process registration.
- **Implementation**: `spawn_request_thread::nym-vpn-core/crates/nym-split-tunnel/src/windows/mod.rs`
- **Implementation**: `DeviceHandle.new::nym-vpn-core/crates/nym-split-tunnel/src/windows/driver.rs`
- **Implementation**: `DeviceHandle.new_handle_only::nym-vpn-core/crates/nym-split-tunnel/src/windows/driver.rs`
- **Implementation**: `DeviceHandle.reinitialize::nym-vpn-core/crates/nym-split-tunnel/src/windows/driver.rs`

#### Scenario: NYM-VPN-SCE-01497 — Successful startup
- **WHEN** the request thread starts, the driver service starts successfully, and the device handle opens and initializes without error
- **THEN** the handle is delivered to the caller through the initialization channel and the thread proceeds to service requests

#### Scenario: NYM-VPN-SCE-01498 — Device fails to open or initialize after the service starts
- **WHEN** `start_driver_service` succeeds but opening or initializing the `DeviceHandle` fails
- **THEN** the driver service is stopped again, the error is sent through the initialization channel, and the request thread exits without servicing any requests

#### Scenario: NYM-VPN-SCE-01499 — Driver was left in a non-Started state from a previous run
- **WHEN** `DeviceHandle::new` queries the driver state immediately after opening the device and finds it is not `Started`
- **THEN** the driver is reset before `IOCTL_ST_INITIALIZE` and process registration are issued

### Requirement: NYM-VPN-REQ-00448 — Shutdown resets the driver before unloading it, and never unloads if the reset failed
On a stop request, the request thread SHALL first attempt to reset the driver, SHALL always tear down its own path/volume monitors and clear its excluded-process tracking regardless of the reset outcome, and SHALL only call `stop_driver_service` — unloading the kernel driver — when the reset succeeded; if the reset failed, the driver service SHALL be left running rather than unloaded, since unloading an unreset driver can crash the system.
- **Implementation**: `spawn_request_thread::nym-vpn-core/crates/nym-split-tunnel/src/windows/mod.rs`

#### Scenario: NYM-VPN-SCE-01500 — Clean shutdown
- **WHEN** a stop request is handled and the driver reset succeeds
- **THEN** the device handle is dropped, the driver service is stopped, and the reset result is returned as success

#### Scenario: NYM-VPN-SCE-01501 — Reset fails during shutdown
- **WHEN** a stop request is handled and resetting the driver returns an error
- **THEN** the device handle is still dropped and local state is still cleared, but the driver service is never stopped, and the reset error is returned to the caller
