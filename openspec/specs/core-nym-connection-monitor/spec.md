# nym-connection-monitor

## Purpose

`nym-connection-monitor` is a small, socket-agnostic crate that continuously verifies whether an already-established tunnel can still carry traffic to the public internet. It defines a `ConnectionProbe` trait with ICMP and TCP implementations (plus a mock implementation used only in tests) and a `ConnectionMonitor` task that repeatedly sends a probe, paces retransmission to avoid flooding, and reports `Viable`/`IntermittentFailure`/`Failed` events over an unbounded channel. It is consumed by the `nym-vpn-lib` tunnel state machine's `TunnelMonitor` (`nym-vpn-core/crates/nym-vpn-lib/src/tunnel_state_machine/tunnel_monitor.rs`), which constructs an ICMP probe bound to the exit tunnel interface (falling back to a TCP probe if ICMP setup fails), spawns a `ConnectionMonitor` with a tunnel-type-appropriate `TimingConfig`, and folds its events together with metadata-endpoint reachability to decide when to emit `TunnelMonitorEvent::Up` or `TunnelMonitorEvent::ConnectionFailed`. This spec covers only the probe/monitor internals that produce those `Viable`/`Failed` events; the decision of what to do with them (blaming and blacklisting the entry/exit gateway, treating a healthy metadata path as viable, deferring teardown) belongs to `core-tunnel-state-machine`'s "Tunnel health is verified before Connected" requirement and is not restated here. The crate depends on `surge-ping` for ICMP, `socket2`/`tokio::net::TcpSocket` for TCP, `nix` for interface-name-to-index lookups on iOS/macOS, `tokio-util::CancellationToken` for shutdown, and `nym-common` for error-chain tracing.

## Requirements

### Requirement: NYM-VPN-REQ-00392 — Connection viability is tracked as a phase-driven state machine
The system SHALL maintain an internal `State` (current `Phase`, a three-valued `ConnectionStatus` of `Undetermined`/`Viable`/`Failed`, a retry counter, and last-sent/last-reply timestamps) that starts in `Phase::Initial` with `ConnectionStatus::Undetermined` and retry `0`, and SHALL permanently promote the phase from `Initial` to `Monitoring` the first time a probe succeeds.
- **Implementation**: `State::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`
- **Implementation**: `Phase::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`
- **Implementation**: `ConnectionMonitor.run::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`

#### Scenario: NYM-VPN-SCE-01334 — Monitor starts undetermined in the initial phase
- **WHEN** a `ConnectionMonitor` is spawned
- **THEN** its state begins as `Phase::Initial`, `ConnectionStatus::Undetermined`, with retry `0`

#### Scenario: NYM-VPN-SCE-01335 — First success promotes the phase permanently
- **WHEN** the very first probe (sent while `Phase::Initial`) succeeds
- **THEN** the phase becomes `Phase::Monitoring` and stays `Monitoring` for the remainder of the task's life, including through later probe failures

#### Scenario: NYM-VPN-SCE-01336 — A monitoring-phase failure does not revert the phase
- **WHEN** a single probe fails while `Phase::Monitoring` and a later probe then succeeds
- **THEN** the monitor reports `IntermittentFailure { retry: 1 }` followed by `Viable`, and remains in `Phase::Monitoring` throughout (it does not fall back to the initial phase's timeout/retry budget)

### Requirement: NYM-VPN-REQ-00393 — Consecutive probe failures beyond the phase's retry budget are reported as Failed
The system SHALL increment the retry counter on every probe error, SHALL emit `ConnectionStatusEvent::IntermittentFailure { retry }` while the counter is at or below the active phase's `max_retry_count`, SHALL emit `ConnectionStatusEvent::Failed` once the counter exceeds it, and SHALL reset the retry counter to `0` and emit `ConnectionStatusEvent::Viable` the moment any subsequent probe succeeds, regardless of the prior status.
- **Implementation**: `ConnectionMonitor.run::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`
- **Implementation**: `ConnectionStatusEvent::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`

#### Scenario: NYM-VPN-SCE-01337 — Failures below the threshold are intermittent
- **WHEN** probes fail while retry is within `max_retry_count` (e.g. attempts 1 through 3 of a 3-retry budget)
- **THEN** each failure emits `IntermittentFailure { retry: <n> }` with the incrementing attempt number

#### Scenario: NYM-VPN-SCE-01338 — Exceeding the retry budget declares the connection failed
- **WHEN** a probe fails and the retry counter becomes greater than `max_retry_count`
- **THEN** the monitor emits `ConnectionStatusEvent::Failed` instead of another `IntermittentFailure`

#### Scenario: NYM-VPN-SCE-01339 — Recovery after failures resets state
- **WHEN** a probe succeeds after one or more prior failures (whether or not the retry budget was exceeded)
- **THEN** the retry counter resets to `0` and `ConnectionStatusEvent::Viable` is emitted

### Requirement: NYM-VPN-REQ-00394 — Probe retransmission is paced to avoid flooding, and successful checks idle for the configured periodicity
The system SHALL, on a probe error, schedule the next probe at `last_sent_at + timeout` (the active phase's timeout) rather than immediately, so that a probe error faster than its timeout does not cause a retransmission flood; SHALL, on a probe success, schedule the next probe at `probe_periodicity` after the completion timestamp; and SHALL abort the monitor task with `Error::ComputeNextProbeTime` if either computation overflows the clock.
- **Implementation**: `ConnectionMonitor.run::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`
- **Implementation**: `Error::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`

#### Scenario: NYM-VPN-SCE-01340 — Fast failures are paced at fixed intervals
- **WHEN** a probe repeatedly fails faster than its configured timeout
- **THEN** each subsequent probe is sent exactly one `timeout` interval after the previous one was sent, not immediately after the failure

#### Scenario: NYM-VPN-SCE-01341 — Successful probes idle for the periodicity
- **WHEN** a probe succeeds after some latency
- **THEN** the next probe is sent `probe_periodicity` after the successful probe's completion time, not after its send time

#### Scenario: NYM-VPN-SCE-01342 — Clock overflow aborts the task
- **WHEN** adding the timeout or periodicity to the current instant would overflow
- **THEN** `run()` returns `Err(Error::ComputeNextProbeTime(instant, delay))` and the monitor task ends instead of looping forever

### Requirement: NYM-VPN-REQ-00395 — The monitor runs as a cancellable task that always sends an immediate first probe
The system SHALL, on `ConnectionMonitor::spawn`, send the first probe immediately (using the initial phase's timeout, with no preceding delay) inside a new `tokio` task, SHALL exit the run loop with `Ok(())` as soon as the shared `CancellationToken` is cancelled (abandoning any in-flight probe or pending timer), and SHALL log (rather than propagate) a failure to deliver an event when the event receiver has been dropped.
- **Implementation**: `ConnectionMonitor.spawn::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`
- **Implementation**: `ConnectionMonitor.run::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`

#### Scenario: NYM-VPN-SCE-01343 — Spawn sends the first probe with no initial delay
- **WHEN** `ConnectionMonitor::spawn` is called
- **THEN** the probe's `send` is invoked before the run loop waits on any timer, using `initial_probe_timeout`

#### Scenario: NYM-VPN-SCE-01344 — Cancellation stops the loop promptly
- **WHEN** the `shutdown_token` passed to `spawn` is cancelled while a probe or retry timer is pending
- **THEN** the `select!` loop takes the cancellation branch and `run()` returns `Ok(())` without waiting for the in-flight probe or timer

#### Scenario: NYM-VPN-SCE-01345 — A closed event channel does not stop monitoring
- **WHEN** the `UnboundedReceiver` half of the event channel has been dropped
- **THEN** `send_event` logs an error and the monitor continues probing and updating its internal state

### Requirement: NYM-VPN-REQ-00396 — Distinct timing profiles balance responsiveness against network and battery overhead per tunnel type
The system SHALL provide `TimingConfig::mixnet()` with 10 s timeouts and 5 retries in both phases and a 60 s periodicity; `TimingConfig::two_hop_icmp()` with a 3 s/5-retry initial phase, a 5 s/3-retry monitoring phase, and a 10 s periodicity; and `TimingConfig::two_hop_tcp()` with 10 s timeouts in both phases, 5 initial and 3 monitoring retries, and a 20 s periodicity.
- **Implementation**: `TimingConfig.mixnet::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`
- **Implementation**: `TimingConfig.two_hop_icmp::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`
- **Implementation**: `TimingConfig.two_hop_tcp::nym-vpn-core/crates/nym-connection-monitor/src/connection_monitor.rs`

#### Scenario: NYM-VPN-SCE-01346 — Mixnet profile is conservative
- **WHEN** `TimingConfig::mixnet()` is used
- **THEN** both `initial_probe_timeout` and `monitoring_probe_timeout` are 10 s, both retry counts are 5, and `probe_periodicity` is 60 s

#### Scenario: NYM-VPN-SCE-01347 — Two-hop ICMP profile is aggressive
- **WHEN** `TimingConfig::two_hop_icmp()` is used
- **THEN** the initial phase uses a 3 s timeout with 5 retries, the monitoring phase uses a 5 s timeout with 3 retries, and successful pings repeat every 10 s

#### Scenario: NYM-VPN-SCE-01348 — Two-hop TCP profile relaxes timeouts for handshake latency
- **WHEN** `TimingConfig::two_hop_tcp()` is used
- **THEN** both phases use a 10 s timeout (looser than the ICMP profile) with 5 initial and 3 monitoring retries, and successful checks repeat every 20 s

### Requirement: NYM-VPN-REQ-00397 — Connectivity is probed through pluggable ICMP and TCP implementations of a common trait
The system SHALL define a `ConnectionProbe` trait (`async fn send(&self, timeout: Duration) -> Result<(), BoxedProbeError>`) implemented independently by `IcmpProbe` (sending a single ICMPv4/ICMPv6 echo request via `surge-ping` with an incrementing `PingSequence` and a fixed `PingIdentifier`) and `TcpProbe` (attempting a non-blocking TCP handshake to the configured address), SHALL let either probe be bound to a specific local address or, on Linux/Android/iOS/macOS, to a named network interface so probe traffic is forced over the tunnel rather than the default route, and SHALL expose `ProbeError::is_timeout` so a caller can distinguish "no reply within the timeout" from other probe failures, `ProbeError::probe_identifier` returning the identifier of the failed probe when available (the ICMP sequence number for timeout and identical-request errors, `None` for TCP probes), and `ProbeError::skip_sentry` (false by default, true for any ICMP send error) so a caller can avoid reporting such errors to Sentry.
- **Implementation**: `ConnectionProbe::nym-vpn-core/crates/nym-connection-monitor/src/connection_probe.rs`
- **Implementation**: `ProbeError::nym-vpn-core/crates/nym-connection-monitor/src/connection_probe.rs`
- **Implementation**: `IcmpProbe.send::nym-vpn-core/crates/nym-connection-monitor/src/icmp_probe.rs`
- **Implementation**: `IcmpProbeConfig.with_interface::nym-vpn-core/crates/nym-connection-monitor/src/icmp_probe.rs`
- **Implementation**: `TcpProbe.send::nym-vpn-core/crates/nym-connection-monitor/src/tcp_probe.rs`
- **Implementation**: `TcpProbeConfig.with_interface::nym-vpn-core/crates/nym-connection-monitor/src/tcp_probe.rs`

#### Scenario: NYM-VPN-SCE-01349 — ICMP probe succeeds only on a timely reply
- **WHEN** `IcmpProbe::send(timeout)` is called
- **THEN** it sends one ICMP echo request with the next sequence number and the probe's configured identifier, and resolves `Ok(())` only if a reply arrives before `timeout`, otherwise an `IcmpProbeError` wrapping `SurgeError::Timeout`

#### Scenario: NYM-VPN-SCE-01350 — TCP probe distinguishes timeout from connection failure
- **WHEN** `TcpProbe::send(timeout)` is called and the underlying `connect()` neither times out nor succeeds
- **THEN** the error is `TcpProbeError` wrapping `EstablishConnection`, whereas exceeding `timeout` before the handshake completes produces `TcpProbeError::Timeout` (`is_timeout()` true)

#### Scenario: NYM-VPN-SCE-01351 — Probes can be bound to the tunnel interface
- **WHEN** `IcmpProbeConfig`/`TcpProbeConfig` is built with `with_interface("wg0")` on Linux, Android, iOS or macOS (or `with_local_address` elsewhere)
- **THEN** the probe's socket is bound to that interface (via `SO_BINDTODEVICE`/`bind_device_by_index_*`, resolving the name to an index on iOS/macOS) or local address before it is used to send probes

### Requirement: NYM-VPN-REQ-00398 — Default probe targets are fixed public hosts shared identically between ICMP and TCP
The system SHALL default `IcmpProbeConfig`/`TcpProbeConfig` to `1.1.1.1` for IPv4 (`default_v4`) and to `2606:4700:4700::1111` for IPv6 (`default_v6`), SHALL use TCP port `80` for the TCP variants, and SHALL let a caller override the target entirely via `IcmpProbeConfig::new`/`TcpProbeConfig::new`.
- **Implementation**: `DEFAULT_IPV4_PROBE_IP::nym-vpn-core/crates/nym-connection-monitor/src/lib.rs`
- **Implementation**: `DEFAULT_IPV6_PROBE_IP::nym-vpn-core/crates/nym-connection-monitor/src/lib.rs`
- **Implementation**: `DEFAULT_TCP_PROBE_PORT::nym-vpn-core/crates/nym-connection-monitor/src/lib.rs`
- **Implementation**: `IcmpProbeConfig.default_v4::nym-vpn-core/crates/nym-connection-monitor/src/icmp_probe.rs`
- **Implementation**: `TcpProbeConfig.default_v4::nym-vpn-core/crates/nym-connection-monitor/src/tcp_probe.rs`

#### Scenario: NYM-VPN-SCE-01352 — IPv4 defaults target Cloudflare's resolver
- **WHEN** `IcmpProbeConfig::default_v4()` or `TcpProbeConfig::default_v4()` is used
- **THEN** the probe target is `1.1.1.1` (TCP additionally targets port `80`)

#### Scenario: NYM-VPN-SCE-01353 — IPv6 defaults use the matching Cloudflare address
- **WHEN** `IcmpProbeConfig::default_v6()` or `TcpProbeConfig::default_v6()` is used
- **THEN** the probe target is `2606:4700:4700::1111`

#### Scenario: NYM-VPN-SCE-01354 — A custom target overrides the default
- **WHEN** `IcmpProbeConfig::new(ip)` or `TcpProbeConfig::new(socket_addr)` is used
- **THEN** the probe targets exactly the supplied address instead of either module default

### Requirement: NYM-VPN-REQ-00399 — A mock probe deterministically simulates outcomes for testing the monitor under virtual time
The system SHALL provide `MockProbe`, an in-crate `ConnectionProbe` implementation that plays back a finite ordered list of `Outcome`s (`Timeout`, `Succeed { after }`, `SendFailure`) followed by an indefinitely-repeating subsequent outcome, SHALL advance the mocked `tokio` clock by the outcome's delay (capped at the caller's `timeout` for `Succeed`, so it never reports success later than the timeout it was given), and SHALL expose `MockProbeError` (`Timeout`, `SendFailure`) implementing `ProbeError` with the same `is_timeout` semantics as the real probes and a `probe_identifier` that always returns `None`.
- **Implementation**: `MockProbe.send::nym-vpn-core/crates/nym-connection-monitor/src/mock_probe.rs`
- **Implementation**: `MockProbe.new::nym-vpn-core/crates/nym-connection-monitor/src/mock_probe.rs`
- **Implementation**: `MockProbe.repeating::nym-vpn-core/crates/nym-connection-monitor/src/mock_probe.rs`
- **Implementation**: `Outcome::nym-vpn-core/crates/nym-connection-monitor/src/mock_probe.rs`
- **Implementation**: `MockProbeError::nym-vpn-core/crates/nym-connection-monitor/src/mock_probe.rs`

#### Scenario: NYM-VPN-SCE-01355 — A finite outcome sequence is followed by the repeating fallback
- **WHEN** `MockProbe::new(vec![Timeout, Timeout], SendFailure)` is probed four times
- **THEN** the first two calls return the two `Timeout` outcomes in order and the third and fourth calls both return `SendFailure`

#### Scenario: NYM-VPN-SCE-01356 — Succeed never exceeds the caller's timeout
- **WHEN** `Outcome::Succeed { after }` has `after` greater than the `timeout` argument passed to `send`
- **THEN** the mocked clock advances only by `timeout` (not by `after`) before resolving `Ok(())`

#### Scenario: NYM-VPN-SCE-01357 — repeating() plays one outcome indefinitely
- **WHEN** `MockProbe::repeating(Outcome::SendFailure)` is probed any number of times
- **THEN** every call returns `MockProbeError::SendFailure` (`is_timeout()` false, `probe_identifier()` `None`)
