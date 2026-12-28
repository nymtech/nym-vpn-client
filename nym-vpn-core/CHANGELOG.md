# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Add ability to prevent connecting to certain gateways using one of the following criteria: identity, country, region. Multiple criteria can be combined for cumulative effect. (https://github.com/nymtech/nym-vpn-client/pull/7575)

### Changed

- `nym-vpnc favorite` commands are moved to `nym-vpnc gateway favorite` (https://github.com/nymtech/nym-vpn-client/pull/7575)

### Fixed

- [Windows] A connection that fails while setting up its network adapters no longer leaves its tunnels and adapters behind, so later attempts no longer keep failing until reboot (https://github.com/nymtech/nym-vpn-client/pull/7509)
- [macOS] Restart the daemon once full disk access is granted, so split tunneling starts working without a manual restart. Restart happens when user opens split tunnel view in the app or during the next call to `nym-vpnc split-tunnel get` which both trigger permission check. (https://github.com/nymtech/nym-vpn-client/pull/7535)

### Removed

- [Desktop] Remove the netstack two-hop mode: the `netstack` setting and `nym-vpnc tunnel set --netstack` are gone, and two-hop always uses two tunnel interfaces (https://github.com/nymtech/nym-vpn-client/pull/7505)

### Fixed

- [Windows] `nym-vpnd uninstall-service` now fails when either the service or the split tunnel driver can't be uninstalled, instead of reporting success unless both fail (https://github.com/nymtech/nym-vpn-client/pull/7532)
- [Linux] Propagate failures to the caller when adding, removing or clearing split tunneling processes (https://github.com/nymtech/nym-vpn-client/pull/7608)
- [Linux] Clearing entire cgroup no longer stops at the first error indicating that the process is no longer a part of given cgroup (https://github.com/nymtech/nym-vpn-client/pull/7608)

### Security

- Encrypt the recovery phrase, account information, device keys and databases stored on the device, using keys protected by the Keychain on iOS and macOS, the Keystore on Android, the TPM (or DPAPI without a TPM) on Windows and `systemd-creds` on Linux. Existing data is encrypted automatically when it's next used. On Linux without `systemd-creds` (systemd older than 256), the keys are only protected by file permissions (https://github.com/nymtech/nym-vpn-client/pull/7592)
- [Linux] `nym-exclude` is no longer setuid root, delegates cgroup inclusion to `nym-vpnd` instead. This fixes a vulnerability that let any local user overwrite the beginning of a root-owned file by setting the `NYM_CGROUP2_FS` environment variable (https://github.com/nymtech/nym-vpn-client/pull/7608)
- [Linux] `nym-vpnd` now verifies that the `cgroup.procs` file used for split tunneling is not a symlink and is located on a cgroup filesystem (normally mounted at `/sys/fs/cgroup`) before writing process IDs to it. This prevents a wrong or malicious `NYM_CGROUP2_FS` path from making the daemon overwrite unrelated files (https://github.com/nymtech/nym-vpn-client/pull/7608)


## [2026.18.0] - 2026-12-16

### Added

- [CLI] `nym-vpnc dns custom set --url` accepts `udp+tcp://HOST[:PORT]` for plain DNS over UDP and TCP, so every server printed by `nym-vpnc dns custom get` can be passed back to `--url` (https://github.com/nymtech/nym-vpn-client/pull/7335)

### Changed

- The clock check at connect now goes through the VPN API client the account calls use, so it tries the same addresses and learns a working one for all of them (https://github.com/nymtech/nym-vpn-client/pull/7421)
- A dVPN connect no longer queues gateway registration behind the start-up nym-api request, because the topology config update is sent without waiting for a reply
- When an account request such as a credential top-up cannot reach the API address, the next request now goes to the next address instead of the same one
- Account registration, free pass redemption and the pairing secret request are no longer resent after the server may have received them, and the public gateway and directory requests try every API address instead of retrying one three times
- [iOS] Limit adblocker SQLite memory per connection instead of setting process-wide heap limits that affected other SQLite databases (https://github.com/nymtech/nym-vpn-client/pull/6963)
- [CLI] `nym-vpnc` prints settings and status as aligned, human readable rows instead of debug output. The `--table-style` option is replaced with the `TABLE_STYLE` environment variable. `gateway list-filtered` is merged into `gateway list`, and `geo-exclusion set` takes `--enabled`, `--listen-port` and `--excluded-countries` options instead of subcommands (https://github.com/nymtech/nym-vpn-client/pull/7335)
- [CLI] `nym-vpnc dns custom set --plain` is renamed to `--udp-tcp`. `--plain` is still accepted (https://github.com/nymtech/nym-vpn-client/pull/7335)

### Fixed

- [Android] The exit check in Fast mode no longer fails on phones that refuse to bind a socket to the VPN interface after recent Android updates. It now tries the bind first and uses the tunnel address only when the bind is refused
- A new connection now uses the refreshed VPN API addresses for its gateway lookup instead of the ones the service started with
- The VPN API client no longer sends the nym HTTP client internal host marker header on the wire (https://github.com/nymtech/nym-vpn-client/pull/7419)
- Changing the bridge mode no longer disconnects and reconnects the tunnel in Mixnet mode, where bridges are not used
- Choosing TLS or SSH as the bridge transport now selects entry gateways that have that bridge, instead of only gateways that have QUIC (https://github.com/nymtech/nym-vpn-client/pull/7460)
- Changing the bridge mode no longer disconnects and reconnects the tunnel in Mixnet mode, where bridges are not used (https://github.com/nymtech/nym-vpn-client/pull/7464)
- With no transport chosen, a bridge that connects but carries no traffic now makes the client try TLS and pick entry gateways that have a TLS bridge, instead of blaming the gateways and giving up
- [Linux] When no polkit authentication agent is running to prompt for a password, `nym-vpnc` now says so and suggests starting one or adding your user to the `nym-vpn` group, instead of reporting a generic authentication failure (https://github.com/nymtech/nym-vpn-client/pull/7402)
- Gateway provider refactor for more stable API, fixing stale values when location changes and errors queuing up (https://github.com/nymtech/nym-vpn-client/pull/7469)


## [2026.17.0] - 2026-12-03

### Added

- [macOS] Add `CreateAccount` (with an optional free pass) and `RedeemFreepass` daemon RPCs, and expose pairing in the uniffi `RpcClient` (https://github.com/nymtech/nym-vpn-client/pull/7178)
- [CLI] Add setting to stop using Quad9 as a default DNS server. See `nym-vpnc dns default quad9 -h` for more info (https://github.com/nymtech/nym-vpn-client/pull/7246)
- [CLI] Add setting to auto connect the tunnel as soon as the VPN service starts but only if account is set. Auto-connects once account is set at runtime too. See `nym-vpnc auto-connect -h` for more info (https://github.com/nymtech/nym-vpn-client/pull/7199)
- [CLI] `nym-vpnc tunnel set --transport-preference` pins the bridge transport to QUIC, TLS or SSH; `auto` clears the pin (https://github.com/nymtech/nym-vpn-client/pull/7195)

### Changed

- `apply_freepass` no longer returns the subscription, and registers an account the VPN API doesn't know yet (https://github.com/nymtech/nym-vpn-client/pull/7178)
- Account commands return `RateLimited`, `FreepassInvalid`, `FreepassAlreadyRedeemed` and `RecurringSubscriptionActive` errors instead of raw vpn-api errors (https://github.com/nymtech/nym-vpn-client/pull/7197)
- uniffi `create_account` takes an optional free pass and redeems it before storing the account; `apply_freepass` is renamed to `redeem_freepass` (https://github.com/nymtech/nym-vpn-client/pull/7235)
- Quad9 is no longer used as a default DNS server when the user or the exit gateway is in France (https://github.com/nymtech/nym-vpn-client/pull/7246)
- [CLI] `nym-vpnc dns` commands are split into `nym-vpnc dns custom` and `nym-vpnc dns default`, e.g. `nym-vpnc dns set` is now `nym-vpnc dns custom set` and `nym-vpnc dns get-default` is now `nym-vpnc dns default get` (https://github.com/nymtech/nym-vpn-client/pull/7246)
- Pin the QR pairing PIN to the devices' public keys (https://github.com/nymtech/nym-vpn-client/pull/7193)
- Stop sending noisy, non-actionable warnings and errors to Sentry (https://github.com/nymtech/nym-vpn-client/pull/7253)
- Network statistics are off by default. Configs saved without a statistics setting migrate to off (https://github.com/nymtech/nym-vpn-client/pull/7277)

### Fixed

- [Windows] Fixed connection failures in dVPN mode with bridges enabled, where more than eight relay endpoints exceeded the firewall's filter capacity (https://github.com/nymtech/nym-vpn-client/pull/7391)
- When a specific entry gateway and exit gateway are selected, the tunnel state machine retries indefinitely instead of stopping after three failed attempts (https://github.com/nymtech/nym-vpn-client/pull/7227)
- [Linux, macOS] Refuse starting `nym-vpnd` if something else is accepting connection on `nym-vpn.sock` to prevent overwriting active UDS socket file. Note: only debug macOS builds use UDS, release builds use XPC that already handles that properly. (https://github.com/nymtech/nym-vpn-client/pull/7200)
- [Linux] The `nym-vpnd` deb package no longer depends on `polkit-1-auth-agent`, so installing it on a system without a desktop doesn't pull in a graphical polkit agent. The dependency moved to the `nym-vpn-app` deb package. On a headless install, run `nym-vpnc` as root or add your user to the `nym-vpn` group (https://github.com/nymtech/nym-vpn-client/pull/7175)
- Fix ad-blocker blocking DNS names that are not valid URL hosts, such as `_minecraft._tcp.192.168.1.66` (https://github.com/nymtech/nym-vpn-client/pull/7255)
- [iOS, Android] Login rejects only an account the VPN API doesn't know. Other VPN API errors no longer block login: the account is stored and checked by the next account sync, as on desktop (https://github.com/nymtech/nym-vpn-client/pull/7225)
- Update nym to the istanbul release, so the daemon rotates between plain and fronted API addresses when the first one is blocked (https://github.com/nymtech/nym-vpn-client/pull/7269)


## [2026.16.0] - 2026-11-18

### Added

- [Linux] Add NetworkManager VPN plugin that can be used to manage VPN connection from system menu. Note that removing VPN from system network settings also disconnects VPN. In all other cases VPN is only managed via UI interaction by user. (https://github.com/nymtech/nym-vpn-client/pull/6873, https://github.com/nymtech/nym-vpn-client/pull/6861)
- Add `NYM_VPN_API_URL_OVERRIDE` compile time environment variable to override VPN API server in `nym-vpnd` during development (https://github.com/nymtech/nym-vpn-client/pull/6962)
- [Android] Expose `apply_freepass` to apply a free pass to the signed-in account (https://github.com/nymtech/nym-vpn-client/pull/7085)
- Add `redeem_freepass` command that creates the stored account on the VPN API with a free pass applied (https://github.com/nymtech/nym-vpn-client/pull/7085)

### Changed

- Strip debug info in release builds (https://github.com/nymtech/nym-vpn-client/pull/7018)
- [Linux] Use the same systemd unit for `nym-vpnd` in the Debian and AUR packages. The daemon restarts only on failure, 2 seconds after it stops, and no longer orders itself relative to `network-pre.target` or `network-online.target` (https://github.com/nymtech/nym-vpn-client/pull/7072)

### Fixed

- Restrict allowed IPs for exit gateway (https://github.com/nymtech/nym-vpn-client/pull/6952)
- Show a specific error when Enhanced connection is On and the entry server has no bridge (https://github.com/nymtech/nym-vpn-client/pull/6973)
- Connect directly in Auto when the entry server has no bridge (https://github.com/nymtech/nym-vpn-client/pull/6976)

### Security

- [Android] Build C/C++ dependencies of `nym-vpn-lib` with `-fstack-protector-strong` (https://github.com/nymtech/nym-vpn-client/pull/6960)
- [Linux, macOS] Disable core dumps of `nym-vpnd`, which would contain the WireGuard private key and account tokens (https://github.com/nymtech/nym-vpn-client/pull/7067, https://github.com/nymtech/nym-vpn-client/pull/7078)
- [Windows] Exclude `nym-vpnd` from Windows Error Reporting so that crash dumps don't contain the WireGuard private key and account tokens (https://github.com/nymtech/nym-vpn-client/pull/7078)
- [macOS] Require user presence with password or Touch ID for account-related operations. Affects the app and the CLI. Use `nym-vpnc authorize` and `nym-vpnc deauthorize` to manage authorization (https://github.com/nymtech/nym-vpn-client/pull/6980)
- Keep the login link received from the website, which carries login data, out of the logs and error messages (https://github.com/nymtech/nym-vpn-client/pull/7086)
- Zeroize the copy of the account's ecash private key taken when deriving the ecash keypair (https://github.com/nymtech/nym-vpn-client/pull/7084)
- Zero WireGuard configuration buffers holding private and preshared keys after passing them to wireguard-go (https://github.com/nymtech/nym-vpn-client/pull/7069)


## [2026.15.0] - 2026-11-05

### Added

- Add a bridge mode (auto, on, off) in place of the QUIC on/off setting (config v14). Auto connects over plain WireGuard first and alternates with the bridge on each retry
- Add `delete_account` command that deletes the account through the VPN API and removes local account data (https://github.com/nymtech/nym-vpn-client/pull/6790)
- Add a `SetBridgeMode` gRPC call and `vpnc tunnel set --bridge-mode` to choose the bridge mode (auto, on or off), replacing the `SetEnableBridges` gRPC call and `vpnc tunnel set --circumvention-transports`, which are removed (breaking: an older desktop app calling `SetEnableBridges` against this daemon gets UNIMPLEMENTED)
- Add `--wait` to `nym-vpnc reconnect` to block until the tunnel has reconnected or failed (https://github.com/nymtech/nym-vpn-client/pull/6849)
- `bridge_transports.enabled` feature flag (`FeatureFlags::bridge_transports_enabled`, uniffi `is_bridge_transports_enabled`) for the v2 bridge transports (TLS and SSH after QUIC). Bridges and QUIC do not depend on it
- `BridgeAddress` in the connection data carries the bridge transport in use (`transport`: QUIC, TLS or SSH)
- When the `bridge_transports.enabled` feature flag is on, a bridge connection tries QUIC for 5 seconds, then races the entry gateway's TLS and SSH bridges. The firewall allows only the bridges being tried, QUIC over UDP and TLS and SSH over TCP, in both the connecting and connected states. With the flag off or unset, QUIC only as before
- Add support for custom secure DNS. Supported protocols: TLS, HTTPS, QUIC, HTTP/3. Currently only cli supports that. No UI support yet. (https://github.com/nymtech/nym-vpn-client/pull/6876)

### Changed

- Read gateway bridge transports from `transports_v2` (falling back to `transports` for older bridges), skipping transport types this build does not know, so gateways can advertise TLS, SSH and future transports without breaking the gateway list
- `nym-vpnc reconnect` now fails when the daemon rejects the reconnect because the tunnel is not set to connect (https://github.com/nymtech/nym-vpn-client/pull/6849)
- [iOS] Flush DNS when changing ad-block setting by reconnecting the tunnel (https://github.com/nymtech/nym-vpn-client/pull/6866)
- `nym-vpnc dns set` no longer removes all custom DNS. Use `nym-vpnc dns clear` instead (https://github.com/nymtech/nym-vpn-client/pull/6876)
- `nym-vpnc dns set` no longer accepts positional argument to configure plain DNS. Use one of the following arguments instead: `--plain`, `--tcp` or `--udp` (https://github.com/nymtech/nym-vpn-client/pull/6876)
- Count bandwidth usage locally and fetch remote gateway quota less frequently to improve mobile battery usage (https://github.com/nymtech/nym-vpn-client/pull/6803)

### Fixed

- Fix the gateway mixnet score being decoded from the general score in the gRPC conversion (https://github.com/nymtech/nym-vpn-client/pull/6859)
- Fix `nym-vpnc connect --wait` waiting forever when the tunnel is already connected (https://github.com/nymtech/nym-vpn-client/pull/6849)
- Fix `nym-vpnc` `--wait` options missing fast tunnel state changes and reporting success when the daemon's event stream ends (https://github.com/nymtech/nym-vpn-client/pull/6849)
- SOCKS5 proxy no longer misses tunnel state updates and reacts to them immediately instead of polling every 2 seconds. Fixed the SOCKS5 proxy sometimes staying on after the VPN disconnected, or turning off right after being enabled (https://github.com/nymtech/nym-vpn-client/pull/6850)
- Stop the internal SOCKS5 mixnet client and its listener on `127.0.0.1:1081` when SOCKS5 is disabled, so the next enable starts a new mixnet client instead of reusing the first session's (https://github.com/nymtech/nym-vpn-client/pull/6854)
- Enabling SOCKS5 now fails when the SOCKS5 address is already in use, instead of reporting success while nothing listens on it (https://github.com/nymtech/nym-vpn-client/pull/6854)
- Stop emitting the same tunnel state twice while connecting the tunnel (https://github.com/nymtech/nym-vpn-client/pull/6852)
- Top-up blocking the shutdown (https://github.com/nymtech/nym-vpn-client/pull/6912)
- Respect cancellation during skew resync after registration failure (https://github.com/nymtech/nym-vpn-client/pull/6953)

### Security

- [Linux] The install script now installs `nym-vpnd`, `nym-socks5-proxy` and `NymVPN.AppImage` as root-owned. Previously, raw installs (the default on distros other than Debian, Ubuntu and Mint) left them owned by the installing user, who could replace them and get code run as root. Existing raw installs stay affected until fixed with `sudo chown root:root /usr/bin/nym-vpnd /usr/bin/nym-socks5-proxy /usr/bin/NymVPN.AppImage`, or until reinstalled with `./install uninstall` followed by `./install` (uninstalling removes `/etc/nym/nym-vpnd.toml`) (https://github.com/nymtech/nym-vpn-client/pull/6914)


## [2026.14.0] - 2026-10-22

### Added

- Expose free trial eligibility (`trialEligible` from the active subscription endpoint) to mobile clients through the account controller (https://github.com/nymtech/nym-vpn-client/pull/6701)
- Expose the Apple introductory-offer eligibility token (`subscription/apple/intro-offer-eligibility`) to the iOS client through the account controller, for StoreKit's `introductoryOfferEligibility` purchase option (https://github.com/nymtech/nym-vpn-client/pull/6701)
- Publish the app update policy, with optional per-platform overrides, from discovery so clients can ask for or require an update (https://github.com/nymtech/nym-vpn-client/pull/6450)
- Add `polkit-1-auth-agent` to deb package dependencies to ensure that components used for graphical password prompts are installed alongside (https://github.com/nymtech/nym-vpn-client/pull/6502)
- Add `nym-vpnc completions <shell>` to generate shell completions, and install bash, zsh and fish completions with the macOS, deb and AUR packages (https://github.com/nymtech/nym-vpn-client/pull/6735)
- [core] QR pairing (https://github.com/nymtech/nym-vpn-client/pull/6730)

### Fixed

- Enter error state on failure to configure local DNS resolver (https://github.com/nymtech/nym-vpn-client/pull/6629)
- Auto selection no longer treats US states as separate jurisdictions: "exclude my country" and the entry/exit country check now compare whole countries only
- Fix panic in logging system initialization (https://github.com/nymtech/nym-vpn-client/pull/6674)
- Rotate logs on iOS and Android on per session basis (https://github.com/nymtech/nym-vpn-client/pull/6679)
- Remove SQLite WAL and shared-memory files (-wal, -shm) along with their databases when wiping local storage. (https://github.com/nymtech/nym-vpn-client/pull/6706)
- Resolve the nyxd, nym-api and VPN API hostnames concurrently when connecting, so a blocked encrypted DNS no longer adds its timeout once per lookup
- Blacklist the gateway that failed registration, entry or exit, instead of always blaming the entry, so retries no longer re-select a failing exit. The connection attempts exceeded message no longer suggests turning on QUIC

### Security

- Decide the route for each resolved IP address individually in the geo-exclusion proxy. Previously, if any address resolved for a domain was excluded, all of that domain’s addresses were routed outside the tunnel. (https://github.com/nymtech/nym-vpn-client/pull/6705)


## [2026.13.0] - 2026-10-09

### Added

- Detect when the diagnostics check should be run (https://github.com/nymtech/nym-vpn-client/pull/5993)
- Persist gateway list to disk, seeded from a built-in list (https://github.com/nymtech/nym-vpn-client/pull/6015)
- [Linux] Authenticate also via UNIX group "nym-vpn" membership, or root (https://github.com/nymtech/nym-vpn-client/pull/6100)
- Configuration profiles: Safest, Most Private, Fastest and Random (https://github.com/nymtech/nym-vpn-client/pull/6073)
- Add `six_months` subscription kind to the vpn-api models and gRPC proto (https://github.com/nymtech/nym-vpn-client/pull/6320)
- Add end-to-end plumbing for dynamically applying DNS fallbacks from Discovery (https://github.com/nymtech/nym-vpn-client/pull/6126)
- [Desktop] Detect conflicting software and report it to the user (https://github.com/nymtech/nym-vpn-client/pull/6122). Temporarily disabled, as it falsely reports DNS interception on systemd-resolved systems

### Changed

- [macOS] Sign cli with net.nymtech.vpn.cli bundle identifier. Add it to client signing requirement. (https://github.com/nymtech/nym-vpn-client/pull/5998)
- Merge rpc-uniffi crate into lib-uniffi (https://github.com/nymtech/nym-vpn-client/pull/6010)
- Fallback to random when no location data available (https://github.com/nymtech/nym-vpn-client/pull/6382)
- Re-order authentication flow and do checks as soon as possible (https://github.com/nymtech/nym-vpn-client/pull/6406)

### Fixed

- Run diagnostics in the background so a slow one no longer blocks other commands, such as disconnect
- Remove a gateway from the blacklist once a tunnel through it connects, so a working server is not hidden from the server list
- Only report connected once both the in-tunnel ping and the gateway metadata check pass, and tear down the tunnel when the ping check fails (removes the metadata-based teardown deferral from #5762 and the connect-on-healthy-metadata fallback from #6091)
- Keep the cached gateway list on the first connect and when a discovery refresh updates the current network, instead of refetching it
- Keep the in-flight location lookup instead of restarting it on each connect or settings update, so automatic gateway selection is less likely to fall back to random
- Treat a built-in or unknown-age gateway cache as stale on startup so a fresh list is fetched (including an on-disk cache older than the Windows system uptime)
- Remove failed pending requests before creating new ones (https://github.com/nymtech/nym-vpn-client/pull/6295)
- [macOS] Fix file permissions for `nym-vpnc` in the macOS installer package, helping ensure the installed application can run correctly (https://github.com/nymtech/nym-vpn-client/pull/6456)
- Auto selection no longer treats US states as separate jurisdictions: "exclude my country" and the entry/exit country check now compare whole countries only


## [2026.12.6] - 2026-09-21

This release has no core changes.


## [2026.12.5] - 2026-09-17

### Fixed

- Fix F-droid reproducible builds (https://github.com/nymtech/nym-vpn-client/pull/6398)


## [2026.12.4] - 2026-09-16

### Added

- Respect the gateway blacklist for "pinned gateways" (https://github.com/nymtech/nym-vpn-client/pull/6272)
- Verify the entry handshake and blacklist entry early if needed (https://github.com/nymtech/nym-vpn-client/pull/6308)

### Fixed

- [iOS] Do not bind LAN custom DNS upstreams to the tunnel interface (https://github.com/nymtech/nym-vpn-client/pull/6369)
- Bump nym `vpn/release/2026.14-amsterdam` to include LP registration clock-skew stamps (https://github.com/nymtech/nym/pull/7150)
- Apply the kill-switch when Connect is pressed while still offline. (https://github.com/nymtech/nym-vpn-client/pull/6265)
- Retry zk-nym credential requests when upstream is unavailable mid-ceremony (https://github.com/nymtech/nym-vpn-client/pull/6258)
- Prevent gateway refresh storm when the API is unreachable (https://github.com/nymtech/nym-vpn-client/pull/6087)
- Avoid blocking daemon command loop when handling recents which may perform network calls (https://github.com/nymtech/nym-vpn-client/pull/6294)
- [Android] Don't use `reqwest` HTTP client to avoid `rustls-platform-verifier` panic (https://github.com/nymtech/nym-vpn-client/pull/6316)
- [Android] Keep a blocking VPN interface up on connect, reconnect, error, offline, and unexpected tunnel down so other apps cannot leak to the ISP. The VPN app is excluded so gateway registration still works. (https://github.com/nymtech/nym-vpn-client/pull/6213) 

### Removed

- Removed the wireguard tunnel handshake checks (https://github.com/nymtech/nym-vpn-client/pull/6342)


## [2026.12.3] - 2026-08-27

### Added

- Pin zk-nym credential requests to the DKG epoch (https://github.com/nymtech/nym-vpn-client/pull/6259)

### Fixed

- Give slow exit handshakes headroom before failing the connection (https://github.com/nymtech/nym-vpn-client/pull/6237)
- [macOS] After disconnect, restore DNS and the physical default route and do not re-apply the kill-switch when already disconnected. (https://github.com/nymtech/nym-vpn-client/pull/6261)
- [Windows] Wait for the VPN service to be running after install (https://github.com/nymtech/nym-vpn-client/pull/6245)


## [2026.12.2] - 2026-08-25

### Changed

- Reduce max tunnel reconnect attempts to 3 and surface an error state when exceeded (https://github.com/nymtech/nym-vpn-client/pull/6178, https://github.com/nymtech/nym-vpn-client/pull/6198)

### Fixed

- Treat Greater China (CN, TW, MO) as a single jurisdiction for gateway auto-selection (https://github.com/nymtech/nym-vpn-client/pull/6192)
- Blacklist entry gateway on repeated pre-handshake failures (https://github.com/nymtech/nym-vpn-client/pull/6178)
- Don't report exit WireGuard handshake as completed on shutdown (https://github.com/nymtech/nym-vpn-client/pull/6178)
- [Android] LAN bypass no longer drops the exit metadata address (https://github.com/nymtech/nym-vpn-client/pull/6188)


## [2026.12.1] - 2026-08-21

### Fixed

- Remove "trace only logging" mode and honor `RUST_LOG` when set (https://github.com/nymtech/nym-vpn-client/pull/6131)

### Changed

- Local DNS resolver will respond with `serv_fail` on timeout from upstream DNS server (https://github.com/nymtech/nym-vpn-client/pull/6132)
- Remove IPv6 DNS addresses from default DNS configuration due to reliability issues (https://github.com/nymtech/nym-vpn-client/pull/6132)


## [2026.12.0] - 2026-08-18

### Added

- [CLI] Add short option `-l` for `nym-vpnc status --listen` (https://github.com/nymtech/nym-vpn-client/pull/5839)
- Recents manager for storing successful gateway connections (https://github.com/nymtech/nym-vpn-client/pull/5903)
- Favorites manager for storing UI favorites (https://github.com/nymtech/nym-vpn-client/pull/5914)
- Geo-Exclusion now supports Russia (https://github.com/nymtech/nym-vpn-client/pull/5917)
- If the host doesn't have an IPv6 address then split tunnelling is disabled for IPv6 (https://github.com/nymtech/nym-vpn-client/pull/6052)
- Infer device time from VPN API `Date` header and use skew-corrected time for registration and bandwidth top-ups (https://github.com/nymtech/nym-vpn-client/pull/5880, https://github.com/nymtech/nym-vpn-client/pull/5899, https://github.com/nymtech/nym-vpn-client/pull/5912)
- Move zk-nym credential handling into a dedicated credential fetcher plugged into the bandwidth controller (https://github.com/nymtech/nym-vpn-client/pull/5888)
- Get recent gateways without a running service (https://github.com/nymtech/nym-vpn-client/pull/5906)
- Notify HTTP client of network reconfiguration to avoid false interference detection (https://github.com/nymtech/nym-vpn-client/pull/5731)

### Changed

- While in Connected state swap internal resolver to use custom DNS (via system resolver). (https://github.com/nymtech/nym-vpn-client/pull/5674)
- Use "Auto" for entry and exit selectors independently (https://github.com/nymtech/nym-vpn-client/pull/5962)
- Shift bridge logic back to `nym-bridges` crate and add dependency without changing underlying interface or model. (https://github.com/nymtech/nym-vpn-client/pull/5928)
- QUIC bridges wait 21s for the first WireGuard packet (was 10s).
- Rename VPN bandwidth controller to bandwidth monitor (https://github.com/nymtech/nym-vpn-client/pull/5887)
- Enable `cgroup2` feature by default (https://github.com/nymtech/nym-vpn-client/pull/5873)
- Split mixnet tuning into continuous and background cover traffic settings (https://github.com/nymtech/nym-vpn-client/pull/6056)

### Fixed

- Ad-blocker and nym-socks5-proxy files are no longer stored in the network directory. (https://github.com/nymtech/nym-vpn-client/pull/5826)
- Improve behavior of forwarding resolver by not sending empty response when hostname resolution fails. Instead simulate timeout to let clients retry more aggressively. (https://github.com/nymtech/nym-vpn-client/pull/5832)
- When no VPN tunnel is active the geo-exclusion feature rejects non-excluded traffic. (https://github.com/nymtech/nym-vpn-client/pull/5872)
- Timeout initial location lookup after 5s and fall back to random location on API issues (https://github.com/nymtech/nym-vpn-client/pull/6104)
- Fix race of initial location querying (https://github.com/nymtech/nym-vpn-client/pull/6103)
- [Android] Fix stall when connecting with geo location disabled (https://github.com/nymtech/nym-vpn-client/pull/5994)
- Fix file permissions on the log directory (https://github.com/nymtech/nym-vpn-client/pull/6012)
- Use correct field names for family and staking data (https://github.com/nymtech/nym-vpn-client/pull/5859)
- [iOS] Reduce WireGuard socket churn on path updates (https://github.com/nymtech/nym-vpn-client/pull/5868)
- [Android] Bind metadata client to the tunnel interface (https://github.com/nymtech/nym-vpn-client/pull/5842)


## [2026.11.0] - 2026-07-10

### Added

- [iOS] Send network stats over the tunnel interface (https://github.com/nymtech/nym-vpn-client/pull/5564)
- Store gateway independence notification toggle (https://github.com/nymtech/nym-vpn-client/pull/5586)

### Changed

- Permit API networking in error state in order to refresh account data (https://github.com/nymtech/nym-vpn-client/pull/5623)
- Increase timeout for TCP-based probe for connection monitoring in two-hop mode (https://github.com/nymtech/nym-vpn-client/pull/5803)

### Fixed

- Fix missing "recursion available" flag in DNS responses, passthrough authority and additional records (https://github.com/nymtech/nym-vpn-client/pull/5546)
- Provide escape hatch when reconnecting the tunnel in "time desynced" error state (https://github.com/nymtech/nym-vpn-client/pull/5551)
- Race when network usage spikes happen during longer bandwidth checks, disconnecting the client from the server (https://github.com/nymtech/nym-vpn-client/pull/5618)
- [macOS] Disable authentication when flag is set (https://github.com/nymtech/nym-vpn-client/pull/5645)
- [iOS] Fix metadata endpoint not being reached for exit tunnel (https://github.com/nymtech/nym-vpn-client/pull/5728)
- Fix going into Connected state when metadata endpoint might not work (https://github.com/nymtech/nym-vpn-client/pull/5750)
- [Linux] Disable NetworkManager's connectivity check before applying firewall rules (https://github.com/nymtech/nym-vpn-client/pull/5801)
- [iOS] Skip ad-blocking rules that do not block by domain (https://github.com/nymtech/nym-vpn-client/pull/5658)
- [iOS] Handle sub-domain blocking (https://github.com/nymtech/nym-vpn-client/pull/5810)
- [macOS] Skip catch-all NAT masquerade when split tunneling is active (macOS >=14.6, <15.1 only). (https://github.com/nymtech/nym-vpn-client/pull/5569)
- [Android] Fix old Android devices failing to bind for metadata endpoint (https://github.com/nymtech/nym-vpn-client/pull/5878)

### Removed

- Removed mixnet tuning feature flag (https://github.com/nymtech/nym-vpn-client/pull/5581)


## [2026.10.0] - 2026-06-09

### Added

- Node family restriction and possibility to check for probable gateway selection before connection (https://github.com/nymtech/nym-vpn-client/pull/5285)
- Enable detection for bad gateways even when specifically selected (https://github.com/nymtech/nym-vpn-client/pull/5429)
- Add better exit gateway wireguard handshake checking to mitigate ICMP ping failures (https://github.com/nymtech/nym-vpn-client/pull/5481)
- Gateway subnet check included in subnet independence criteria (https://github.com/nymtech/nym-vpn-client/pull/5484)
- [Linux] Add fallback for polkit policy path (https://github.com/nymtech/nym-vpn-client/pull/5528)

### Changed

- Change default entry and exit points to random (https://github.com/nymtech/nym-vpn-client/pull/5378)
- Enable secure DNS for requests forwarded by local resolver (https://github.com/nymtech/nym-vpn-client/pull/5458)

### Fixed

- [Android] Diagnostic doesn't panic because of uninitialized context (https://github.com/nymtech/nym-vpn-client/pull/5415)
- [Windows] Fix a crash when the network reconnected (https://github.com/nymtech/nym-vpn-client/pull/5508)
- [Linux] LP firewalled by allowed_endpoints (https://github.com/nymtech/nym-vpn-client/pull/5516)


## [1.30] - 2026-05-29

### Added

- [iOS] Introduce ad-blocker. (https://github.com/nymtech/nym-vpn-client/pull/5227)

### Fixed

- Fix panic when restoring default routes (https://github.com/nymtech/nym-vpn-client/pull/5225)
- Fix adblocker deactivation caused by remote returning embedded HTTP errors (https://github.com/nymtech/nym-vpn-client/pull/5302)
- Don't reuse entry gateway when registering fails (https://github.com/nymtech/nym-vpn-client/pull/5379)
- [macOS] Daemon checks against the correct ID for its own signature (https://github.com/nymtech/nym-vpn-client/pull/5390)

### Changed

- Disable automatic gateway elections and revert back to hard-coded `Explicit` mode (https://github.com/nymtech/nym-vpn-client/pull/5436)


## [1.29.2] - 2026-05-04

### Fixed

- [Windows] Fix missing IPv4 on mixnet tunnel adapter (https://github.com/nymtech/nym-vpn-client/pull/5206)


## [1.29.1] - 2026-04-29

### Changed

- Switch platform to patched `2026.7-tola`


## [1.29.0] - 2026-04-29

### Added

- Quick connect algorithm (https://github.com/nymtech/nym-vpn-client/pull/5112)
- Add TCP listener for local DNS resolver (https://github.com/nymtech/nym-vpn-client/pull/5113)
- Add SOCKS5 Proxy process to implement Geo Exclusion (https://github.com/nymtech/nym-vpn-client/pull/5078)
- Disable client verifications on daemon flag for debug purposes (https://github.com/nymtech/nym-vpn-client/pull/5148)
- [Android] Add Geo Exclusion support via SOCKS5 Proxy (https://github.com/nymtech/nym-vpn-client/pull/5160)
- Propagate `fairUsage.dataUnavailable` from API through to clients so a database outage no longer surfaces as a bandwidth-exceeded error (https://github.com/nymtech/nym-vpn-client/pull/5217)

### Changed

- [macOS] Use endpoint-security framework directly instead of parsing eslogger output (https://github.com/nymtech/nym-vpn-client/pull/4749)

### Fixed

- Fix false bandwidth-exceeded errors when the VPN API fair-usage database is temporarily unavailable (https://github.com/nymtech/nym-vpn-client/pull/5217)
- Fix accounts incorrectly appearing inactive due to malformed API timestamp fields (https://github.com/nymtech/nym-vpn-client/pull/5217)
- [iOS/macOS] Fix account summary fetch errors being silently swallowed, leaving the UI in an unresponsive state (https://github.com/nymtech/nym-vpn-client/pull/5217)
- Unify `VpnAccountSummary` timestamp parsing through a single `parse_timestamp` helper that warns on malformed input. Only `fair_usage.resetsOnUtc` soft-fails to `None`; subscription and auth-method timestamps now propagate `PayloadError` so a bad payload fails loudly instead of silently flipping subscriptions to inactive (root cause of NYM-1156 "Requesting ZkNyms" / "Get Started" hangs on v2.22.0 iOS).
- [iOS/macOS] Stop swallowing errors from `fetchAccountSummary` with `try?`; log a sanitized line (error type only, no raw payload string) and set `accountSummaryLastFetchFailed` so the UI can observe failure without parsing device logs.
- [Linux] Add Polkit as deb and arch dependency (https://github.com/nymtech/nym-vpn-client/pull/5143)


## [1.28.0] - 2026-04-14

### Added

- [Windows] App Split Tunnelling (https://github.com/nymtech/nym-vpn-client/pull/4908).
- CLI: add command to list processes excluded from VPN tunnel: `nym-vpnc split-tunnel excluded-processes` (https://github.com/nymtech/nym-vpn-client/pull/4905)
- [Linux] Add support for per-app split-tunneling (https://github.com/nymtech/nym-vpn-client/pull/5001).

### Changed

- Stream SelectedGateways via buffered selection (https://github.com/nymtech/nym-vpn-client/pull/5037)

### Fixed

- [macOS] Fix bug in XPC buffering between XPC and gRPC layers (https://github.com/nymtech/nym-vpn-client/pull/4985)


## [1.27.0] - 2026-03-31

- [macOS] XPC as transport layer between clients and daemon (https://github.com/nymtech/nym-vpn-client/pull/4695)
- [macOS] Authentication layer for windows, feature gated (https://github.com/nymtech/nym-vpn-client/pull/4802)
- Activate authentication layer on all desktop platforms (https://github.com/nymtech/nym-vpn-client/pull/4856)

### Fixed

- [macOS] XPC client stall when daemon is not running (https://github.com/nymtech/nym-vpn-client/pull/4973)


## [1.26.0] - 2026-03-17

### Added

- [CLI] `nym-vpnc account set` now uses `--location blockchain`; aliases keep legacy `--mode decentralised` and `--mode decentralized` working.
- [CLI] `nym-vpnc account obtain-ticketbooks` subcommand renamed (legacy alias `decentralised-obtain-ticketbooks` still works). `--source` (currently parsed but all sources route to smartcontract backend).


## [1.25.0] - 2026-03-02

### Added

- [Windows] Authentication layer for windows, still feature gated (https://github.com/nymtech/nym-vpn-client/pull/4618)
- [macOS] Add support for per-app split-tunneling (https://github.com/nymtech/nym-vpn-client/pull/4694)

### Fixed

- Detect time travel and sleep when obtaining remote time (https://github.com/nymtech/nym-vpn-client/pull/4604)


## [1.24.0] - 2026-02-12

### Added

- Added privy UI feature flag (https://github.com/nymtech/nym-vpn-client/pull/4223)
- Added TraceID and SpanID for the account controller commands (https://github.com/nymtech/nym-vpn-client/pull/4426)
- Added mixnet tuning feature flag (https://github.com/nymtech/nym-vpn-client/pull/4514)
- [Linux] Password-based authentication for clients that attempt to connect to daemon; feature gated until front-end is implemented (https://github.com/nymtech/nym-vpn-client/pull/4538)

### Changed

- Changed VPN API HTTP timeout from 60s to 30s. (https://github.com/nymtech/nym-vpn-client/pull/4604)
-

### Fixed

- Fix discovery propagation bug (https://github.com/nymtech/nym-vpn-client/pull/4226)
- Ensure that vpn topology is refreshed periodically when connecting (https://github.com/nymtech/nym-vpn-client/pull/4228)
- [Android] Bypass local DNS servers (https://github.com/nymtech/nym-vpn-client/pull/4347)
- Fix gateway cache and topology cache not being invalidated when remote discovery updates are received. Note: Manual environment switching still requires daemon/app restart (https://github.com/nymtech/nym-vpn-client/pull/4464)

### Removed

- Removed credentials mode feature flag from code base (https://github.com/nymtech/nym-vpn-client/pull/4223)

### Changed

- [Android] Enable debug logs in production builds for core library (https://github.com/nymtech/nym-vpn-client/pull/4405)
- [Android] Print library logs to file, in addition to the existing logcat (https://github.com/nymtech/nym-vpn-client/pull/4432)


## [1.21.0] - 2025-12-15

### Added

- Add custom DNS setting for mobile platforms (https://github.com/nymtech/nym-vpn-client/pull/4106)
- Login with signature string in addition to mnemonic (https://github.com/nymtech/nym-vpn-client/pull/4117)
- SOCKS5 proxy can now be controlled via `nym-vpnc` (https://github.com/nymtech/nym-vpn-client/pull/4148)

### Fixed

- Increase the number of Windows firewall slots (https://github.com/nymtech/nym-vpn-client/pull/4072)
- Enable two-hop by default (https://github.com/nymtech/nym-vpn-client/pull/4090)

### Changed

- Update default entry and exit points to Switzerland (https://github.com/nymtech/nym-vpn-client/pull/XXX)

### Removed

- CLI: remove legacy call to connect the tunnel (https://github.com/nymtech/nym-vpn-client/pull/4094)


## [1.20.0] - 2025-12-01

### Added

- Custom DNS servers can be used, instead of the pre-defined ones. They can be set and cleared using the CLI `nym-vpnc dns` command (https://github.com/nymtech/nym-vpn-client/pull/4015)

### Changed

- Rotate wireguard keys every 1-2 weeks, if disconnected (https://github.com/nymtech/nym-vpn-client/pull/3788)
- When querying for bandwidth, retry once on failure (https://github.com/nymtech/nym-vpn-client/pull/3922).

### Fixed

- Avoid connection looping by temporarily blacklisting the entry gateway (https://github.com/nymtech/nym-vpn-client/pull/4047)


## [1.19.0] - 2025-11-19

### Added

- Implement a TCP-based probe as a fallback for connection monitoring when ICMP is unavailable. (https://github.com/nymtech/nym-vpn-client/pull/3868)
- Expose A/C's `RequestingZkNyms` state to UI for in app payment flows (https://github.com/nymtech/nym-vpn-client/pull/3925)

### Changed

- Rotate wireguard keys every 1-2 weeks, if disconnected (https://github.com/nymtech/nym-vpn-client/pull/3788)
- When querying for bandwidth, retry once on failure (https://github.com/nymtech/nym-vpn-client/pull/3922).

### Fixed

- [macOS] Prevent resetting state for non-tunnel DNS connections (https://github.com/nymtech/nym-vpn-client/pull/3899)
- Filter out gateways that might be blacklisted by mixnet (https://github.com/nymtech/nym-vpn-client/pull/3948)

### Removed

- Remove unnecessary DNS resolutions on mobile platforms where there is no configurable firewall. (https://github.com/nymtech/nym-vpn-client/pull/3913)


## [1.18.0] - 2025-11-03

### Added

- Add new CLI commands to manage sentry and anonymous network statistics collection (https://github.com/nymtech/nym-vpn-client/pull/3695)
- Add tunnel connection monitoring (https://github.com/nymtech/nym-vpn-client/pull/3724)
- Backend QUIC filtering for desktop (https://github.com/nymtech/nym-vpn-client/pull/3746)
- Fallback on mixnet channel if metadata endpoint is not available (https://github.com/nymtech/nym-vpn-client/pull/3747)
- Library exposing the command for manual wireguard key rotation (https://github.com/nymtech/nym-vpn-client/pull/3870)

### Changed

- Use two keypairs (entry & exit) per gateway (https://github.com/nymtech/nym-vpn-client/pull/3591)
- Disable system DNS resolver fallback on primary resolver failure (https://github.com/nymtech/nym-vpn-client/pull/3832)

### Fixed

- Fix mixnet listener timeout not being set (https://github.com/nymtech/nym-vpn-client/pull/3715)
- Prevent account controller from networking while state machine is in offline state (https://github.com/nymtech/nym-vpn-client/pull/3723)
- [macOS] Log error instead of failing when removing keys from dynamic store during DNS reset. (https://github.com/nymtech/nym-vpn-client/pull/3711)
- CLI: fix hang when calling `nym-vpnc disconnect --wait` in disconnected state. (https://github.com/nymtech/nym-vpn-client/pull/3743)
- Don't log a warning on some expected value from the API (https://github.com/nymtech/nym-vpn-client/pull/3763)
- Fix no gateway id problem (https://github.com/nymtech/nym-vpn-client/pull/3768)
- [Windows] Wait for network interface addresses become usable before starting the tunnel (https://github.com/nymtech/nym-vpn-client/pull/3773)
- Fix network environment updates not being made available for grpc clients (https://github.com/nymtech/nym-vpn-client/pull/3805)
- Ensure that default discovery when written to disk is always considered stale (https://github.com/nymtech/nym-vpn-client/pull/3805)
- Make discovery refresh aware of network connectivity (https://github.com/nymtech/nym-vpn-client/pull/3805)
- Fix database cleanup when forgetting account (https://github.com/nymtech/nym-vpn-client/pull/3825)


## [1.17.0] - 2025-10-17

### Added

- Get more gateway details, parse them, and expose them to UI to be shown in the server details page (https://github.com/nymtech/nym-vpn-client/pull/3447)
- Allow for random selection inside a US state (https://github.com/nymtech/nym-vpn-client/pull/3489)
- Add control over LAN sharing when device connection is secured (https://github.com/nymtech/nym-vpn-client/pull/3496)
- The
  `nym-vpnc status --listen` command now prints the daemon configuration when it's changed by other clients (https://github.com/nymtech/nym-vpn-client/pull/3503).
- Users can select residential only exit nodes (https://github.com/nymtech/nym-vpn-client/pull/3560).

### Changed

- LAN sharing is off by default. Use "Allow LAN" setting to allow it (https://github.com/nymtech/nym-vpn-client/pull/3496)
- Differentiate between entry and exit gateway errors (https://github.com/nymtech/nym-vpn-client/pull/3458)
- New CLI command interface. Legacy commands will continue working until the following release. (https://github.com/nymtech/nym-vpn-client/pull/3559)

### Fixed

- Don't retry on disappeared entry or exit gateway and return to UI for selecting again (https://github.com/nymtech/nym-vpn-client/pull/3520)
- Recover from error loop when mixnet client can't reach gateway after a number of retries (https://github.com/nymtech/nym-vpn-client/pull/3694)

### Removed

- Removed countries query (https://github.com/nymtech/nym-vpn-client/pull/3523)


## [1.16.0] - 2025-09-26

### Added

- Expose exit IPs (v4 and v6) as well as gateway version from the core (https://github.com/nymtech/nym-vpn-client/pull/3427)

### Fixed

- Fix edge case where mixnet processor could be blocked from exiting by mixnet listener causing the client to be stuck in disconnecting state (https://github.com/nymtech/nym-vpn-client/pull/3394)
- Fix Sentry extra metadata tag when there is no OS extra info (https://github.com/nymtech/nym-vpn-client/pull/3411)

### Changed

- [macOS] Skip filtering loopback traffic to optimize performance (https://github.com/nymtech/nym-vpn-client/pull/3441)
- Prioritize high performance gateways first, fallback to medium. This rule does not apply when specific gateway is selected explicitly (https://github.com/nymtech/nym-vpn-client/pull/3511)


## [1.15.0] - 2025-09-10

### Added

- Provide metadata to keep track of progress when establishing connection (https://github.com/nymtech/nym-vpn-client/pull/3351)

### Fixed

- [Windows] Embed core version into `winfw.dll` and `libwg.dll` (https://github.com/nymtech/nym-vpn-client/pull/3292)
- Disable mixnet cover traffic in two-hop mode (https://github.com/nymtech/nym-vpn-client/pull/3347)
- Prevent discovery file from becoming stale because it's only refreshed whilst connected (https://github.com/nymtech/nym-vpn-client/pull/3377)

### Changed

- Daemon global and service configuration is now stored in JSON format, allowing versioning to be
  supported (https://github.com/nymtech/nym-vpn-client/pull/3344).
- Use intra-tunnel endpoint for querying and topping up bandwidth, replacing the mixnet channel (https://github.com/nymtech/nym-vpn-client/pull/3316)


## [1.14.0] - 2025-08-26

### Added

- Introduce more extensive entry/exit country parsing in
  nym-vpn-cli (https://github.com/nymtech/nym-vpn-client/pull/3235)

### Changed

- Upgrade Nym platform to emmental release (https://github.com/nymtech/nym-vpn-client/pull/3155)
- Enable anonymous network statistics collection by default in the daemon, only for new
  installations (https://github.com/nymtech/nym-vpn-client/pull/3265)
- Reconnect on failure to resolve gateway addresses instead of entering error
  state (https://github.com/nymtech/nym-vpn-client/pull/3268)
- Reconnect to new gateways every 2 failed connection attempts (https://github.com/nymtech/nym-vpn-client/pull/3273)

### Fixed

- Improve shutdown sequence by exiting internal components in the reverse order of their creation. Drain tunnel events
  and deliver them to listeners before exiting the daemon. (https://github.com/nymtech/nym-vpn-client/pull/3185)
- Fix potential infinite loop when sending a disconnect message over mixnet. Limit disconnect timeout to 5 seconds and
  add 500ms delay between retries. (https://github.com/nymtech/nym-vpn-client/pull/3160)
- Prevent gateways refresh from blocking daemon shutdown during
  initialization. (https://github.com/nymtech/nym-vpn-client/pull/3160)
- Add timeout to DNS resolution fixing indefinite connecting
  state. (https://github.com/nymtech/nym-vpn-client/pull/3231)
- [macOS] Fix issues with DNS not being properly reset on disconnect on macOS 15. (https://github.com/nymtech/nym-vpn-client/pull/3232)
- [macOS] Bind DNS resolver to random loopback IP on port 53 to fix compatibility issues with other software, notably
  `dig` and `nslookup`. (https://github.com/nymtech/nym-vpn-client/pull/3232)


## [1.13.1] - 2025-07-30

### Changed

- Update pre-bundled discovery to include account links (https://github.com/nymtech/nym-vpn-client/pull/3167)
- Reduce noisiness of WireGuard logs (https://github.com/nymtech/nym-vpn-client/pull/3169)


## [1.13.0] - 2025-07-29

### Added

- Add setting to toggle IPv6 support.
- vpnd: Add support to toggle network statistics collection.

### Fixed

- Box too large futures to fix stackoverflow on Windows (https://github.com/nymtech/nym-vpn-client/pull/3139)


## [1.12.0] - 2025-07-18

### Added

- Register with locally generated mnemonic (https://github.com/nymtech/nym-vpn-client/pull/2926)
- Probe sends zk-nyms (https://github.com/nymtech/nym-vpn-client/pull/3011)
- Two keypairs per gateway (first part) (https://github.com/nymtech/nym-vpn-client/pull/3035)
- Don't wait on topology fetch from network on state machine start (https://github.com/nymtech/nym-vpn-client/pull/3072)

### Changed

- Use nym cheddar fork (https://github.com/nymtech/nym-vpn-client/pull/3048)

### Removed

- Remove a shutdown timeout for tonic server (https://github.com/nymtech/nym-vpn-client/pull/2938)
- Remove shared mixnet client (https://github.com/nymtech/nym-vpn-client/pull/2967)
- Remove wireguard credential mode flag (https://github.com/nymtech/nym-vpn-client/pull/3021)

### Fixed

- Fix bug that prevented the database(s) from closing gracefully before being
  disposed (https://github.com/nymtech/nym-vpn-client/pull/2925)
- Unblock mixnet client because of a deadlock (https://github.com/nymtech/nym-vpn-client/pull/3039)
- Apply patch to h2 crate so hickory-dns DoH connections consider server go-away close as valid preventing spurious warn
  logging (https://github.com/nymtech/nym-vpn-client/pull/3053)
- Fix task manager dropping immediately on config path not being
  specified (https://github.com/nymtech/nym-vpn-client/pull/3054)
- Fix tunnel connectivity issues by applying route MTU for multihop
  tunnel (https://github.com/nymtech/nym-vpn-client/pull/3051)
- Fix prefetching topology not working at no network daemon boot (https://github.com/nymtech/nym-vpn-client/pull/3072)


## [1.11.0] - 2025-06-18

### Fixed

- Fix persistent mixnet storage failure preventing the client from starting
- Fix issues preventing the daemon from starting without network connectivity
- [macOS] Improve route monitoring and offline detection
