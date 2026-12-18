# xpc

## Purpose

The `xpc` module of the `nym-ipc` crate is the macOS transport between the Nym VPN daemon (`nym-vpnd`) and its clients (`nym-vpnc`, the desktop app, and the Apple app). It wraps an Apple XPC Mach service in a byte stream so that tonic/gRPC can run over it unchanged: the daemon publishes an `NSXPCListener` on the Mach service `net.nymtech.vpn.daemon`, each client opens a privileged `NSXPCConnection` to that name, and both sides exchange raw `NSData` frames through a single Objective-C protocol method `write:`. Each accepted or opened connection is exposed as an `XpcConnection` implementing tokio `AsyncRead` + `AsyncWrite` and tonic `Connected`. All Objective-C objects are created and kept alive on a dedicated single-threaded runtime (`LocalSpawner`) so that non-`Send` Foundation objects never cross threads. Client authentication is delegated to XPC code-signing requirements rather than to the crate's generic authentication layer. This module is only compiled on macOS in release builds or when the `xpc` cargo feature is enabled; debug macOS builds without the feature fall back to a Unix domain socket transport.

## Requirements

### Requirement: NYM-VPN-REQ-00362 — XPC transport is selected by target and build profile and links the Objective-C protocol
The system SHALL compile the `xpc` module only when the target is macOS and either `debug_assertions` is disabled or the `xpc` cargo feature is enabled, SHALL compile `src/xpc/protocols.m` with ARC via the crate build script and link the Foundation framework on macOS, and SHALL force the Objective-C `NSConnectionInterface` protocol metadata to be linked by calling `nym_force_link_xpc_protocols` before building the `NSXPCInterface` for that protocol.
- **Implementation**: `connection_interface::nym-vpn-core/crates/nym-ipc/src/xpc/common.rs`
- **Implementation**: `ensure_xpc_protocols_linked::nym-vpn-core/crates/nym-ipc/src/xpc/common.rs`

#### Scenario: NYM-VPN-SCE-01236 — Release macOS build uses XPC
- **WHEN** `nym-ipc` is built for macOS without `debug_assertions` (or with the `xpc` feature)
- **THEN** `crate::server::create_incoming` delegates to `xpc::incoming`, `crate::client::connect` delegates to `xpc::client::connect` ignoring the socket path argument, and `authentication::Transport` is `XpcConnection`

#### Scenario: NYM-VPN-SCE-01237 — Debug macOS build without the feature uses UDS
- **WHEN** `nym-ipc` is built for macOS with `debug_assertions` and without the `xpc` feature
- **THEN** the `xpc` module is not compiled and the Unix domain socket transport is used instead

#### Scenario: NYM-VPN-SCE-01238 — Connection interface is created
- **WHEN** `connection_interface()` is called
- **THEN** `ensure_xpc_protocols_linked()` runs first and the returned `NSXPCInterface` is built from the runtime protocol named `NSConnectionInterface`, whose only method is `write:(NSData *)`

### Requirement: NYM-VPN-REQ-00363 — Objective-C XPC objects live on a dedicated single-threaded runtime
The system SHALL run every XPC task on a dedicated OS thread that owns a tokio `current_thread` runtime and a `LocalSet`, SHALL dispatch tasks to that thread through an unbounded channel, SHALL give each task a child of the spawner's shutdown token, and SHALL stop accepting tasks once the shutdown token is cancelled.
- **Implementation**: `LocalSpawner::nym-vpn-core/crates/nym-ipc/src/xpc/local_spawner.rs`
- **Implementation**: `LocalSpawner.new::nym-vpn-core/crates/nym-ipc/src/xpc/local_spawner.rs`
- **Implementation**: `LocalSpawner.spawn::nym-vpn-core/crates/nym-ipc/src/xpc/local_spawner.rs`

#### Scenario: NYM-VPN-SCE-01239 — Spawner is created
- **WHEN** `LocalSpawner::new(run_task, shutdown_token)` is called
- **THEN** a new `std::thread` is started that blocks on a `LocalSet`, and `new` returns `Err` only if the `current_thread` tokio runtime cannot be built

#### Scenario: NYM-VPN-SCE-01240 — Task is submitted while running
- **WHEN** `spawn(task)` is called and the runtime thread is alive
- **THEN** `run_task(task, shutdown_token.child_token())` is spawned with `spawn_local` on the dedicated thread

#### Scenario: NYM-VPN-SCE-01241 — Task is submitted after shutdown
- **WHEN** `spawn(task)` is called after the shutdown token has been cancelled and the thread loop has exited
- **THEN** the task is dropped and an error `Thread with LocalSet has shut down` is logged; no panic occurs

#### Scenario: NYM-VPN-SCE-01242 — Shutdown token is cancelled
- **WHEN** the token passed to `LocalSpawner::new` is cancelled
- **THEN** the dispatch loop exits with `biased` priority over pending tasks and the `LocalSet` completes once all spawned tasks finish

### Requirement: NYM-VPN-REQ-00364 — Daemon publishes an XPC listener on the fixed Mach service name
The system SHALL construct the daemon side by creating an `NSXPCListener` for the Mach service name `net.nymtech.vpn.daemon` on the local spawner thread, SHALL install a listener delegate carrying the shared connection interface, the accepted-connection sender, and an optional code-signing requirement, SHALL resume the listener and keep it alive until the shutdown token is cancelled, and SHALL apply the client code-signing requirement from `AuthenticationMaterial.signing_requirements.client_req` unless authentication checks are skipped.
- **Implementation**: `XpcService::nym-vpn-core/crates/nym-ipc/src/xpc/daemon.rs`
- **Implementation**: `XpcService.spawn::nym-vpn-core/crates/nym-ipc/src/xpc/daemon.rs`

#### Scenario: NYM-VPN-SCE-01243 — Daemon is signed and verification is enabled
- **WHEN** `XpcService::spawn(auth_material)` is called with `disable_client_verification == false` and the daemon binary satisfies `signing_requirements.daemon_req`
- **THEN** a debug log `Daemon will do code signing verification for clients` is emitted and every accepted connection has `setCodeSigningRequirement` applied with `client_req`

#### Scenario: NYM-VPN-SCE-01244 — Verification is disabled or the daemon is unsigned
- **WHEN** `disable_client_verification` is `true` or the daemon does not satisfy its own `daemon_req`
- **THEN** a debug log `Daemon will receive any XPC clients` is emitted and no code-signing requirement is applied to accepted connections

#### Scenario: NYM-VPN-SCE-01245 — Listener starts
- **WHEN** the `CreateListener` task runs on the spawner thread
- **THEN** the listener and its delegate are resumed, `Started XPC listener` is logged, and the task holds both objects until the shutdown token is cancelled, then logs `Stopped XPC listener`

#### Scenario: NYM-VPN-SCE-01246 — Runtime thread cannot be created
- **WHEN** `LocalSpawner::new` fails inside `XpcService::spawn`
- **THEN** `spawn` returns that `std::io::Error` and no listener is created

### Requirement: NYM-VPN-REQ-00365 — Each accepted XPC connection is wired into a bidirectional byte stream
The system SHALL, for every new `NSXPCConnection` offered to the listener, export a fresh `ConnectionInterfaceObj` whose `write:` method forwards received bytes into an unbounded channel, SHALL set both the exported and remote object interfaces to the `NSConnectionInterface` interface, SHALL install an invalidation handler that cancels a per-connection shutdown token, SHALL build an `XpcConnection` from the remote proxy, the channel receiver, and that token, SHALL forward it to the service stream, and SHALL resume the connection.
- **Implementation**: `ConnectionInterfaceObj::nym-vpn-core/crates/nym-ipc/src/xpc/common.rs`
- **Implementation**: `ConnectionInterfaceObj.new::nym-vpn-core/crates/nym-ipc/src/xpc/common.rs`
- **Implementation**: `XpcService::nym-vpn-core/crates/nym-ipc/src/xpc/daemon.rs`

#### Scenario: NYM-VPN-SCE-01247 — Connection is accepted
- **WHEN** the listener delegate receives `listener:shouldAcceptNewConnection:` and the service stream is still alive
- **THEN** the delegate returns `true`, the connection is resumed, and the `XpcService` stream yields `Ok(XpcConnection)` for it

#### Scenario: NYM-VPN-SCE-01248 — Service stream has been dropped
- **WHEN** a new connection arrives after the `XpcService` (and its receiver) has been dropped
- **THEN** the delegate logs `Connection could not be forwarded` and returns `false`, rejecting the connection

#### Scenario: NYM-VPN-SCE-01249 — Peer writes data
- **WHEN** the remote peer invokes `write:` on the exported object with an `NSData` payload
- **THEN** the bytes are copied into a `Vec<u8>` and sent on the connection's channel; if the receiver has been dropped an error `Daemon receiver shouldn't be dropped` is logged

#### Scenario: NYM-VPN-SCE-01250 — Peer invalidates the connection
- **WHEN** the `NSXPCConnection` invalidation handler fires
- **THEN** the per-connection shutdown token is cancelled so the associated `XpcConnection` observes the connection as invalidated

### Requirement: NYM-VPN-REQ-00366 — Client opens a privileged XPC connection to the daemon
The system SHALL open a client connection by creating an `NSXPCConnection` to the Mach service `net.nymtech.vpn.daemon` with the `Privileged` option on the local spawner thread, SHALL export its own `ConnectionInterfaceObj`, set both interfaces, install an invalidation handler, and resume the connection, SHALL hand the resulting `XpcConnection` back through a oneshot channel, SHALL attach a drop guard for the connection-level shutdown token so that dropping the `XpcConnection` tears down the Objective-C objects, and SHALL report setup failure as `std::io::Error::other("XPC connection setup failed")`.
- **Implementation**: `connect::nym-vpn-core/crates/nym-ipc/src/xpc/client.rs`
- **Implementation**: `XpcConnection.with_drop_guard::nym-vpn-core/crates/nym-ipc/src/xpc/common.rs`

#### Scenario: NYM-VPN-SCE-01251 — Connection succeeds
- **WHEN** `xpc::client::connect()` is awaited and the spawner task delivers a connection
- **THEN** the returned `XpcConnection` carries a `DropGuard` for the shutdown token, and the spawner task keeps the `NSXPCConnection` alive until that token is cancelled

#### Scenario: NYM-VPN-SCE-01252 — Connection object is dropped by the caller
- **WHEN** the `XpcConnection` returned by `connect()` is dropped
- **THEN** its drop guard cancels the shutdown token, the spawner task waiting on `cancelled()` completes, and the Objective-C connection objects are released

#### Scenario: NYM-VPN-SCE-01253 — Setup fails before a connection is delivered
- **WHEN** the oneshot sender is dropped without sending (for example the spawner thread exits first)
- **THEN** `connect()` returns `Err(std::io::Error::other("XPC connection setup failed"))`

#### Scenario: NYM-VPN-SCE-01254 — Runtime thread cannot be created
- **WHEN** `LocalSpawner::new` fails inside `connect()`
- **THEN** that `std::io::Error` is returned directly

### Requirement: NYM-VPN-REQ-00367 — Reading from an XpcConnection delivers received frames without loss or overlap
The system SHALL implement `AsyncRead` for `XpcConnection` by draining the inbound channel one frame at a time, SHALL copy as many bytes as fit into the caller's `ReadBuf`, SHALL retain any remainder of a frame in an internal carry-over buffer and deliver it on the next `poll_read` before consuming further frames, SHALL return `Ready(Ok(()))` whenever any bytes were written or the channel has closed, and SHALL continue to deliver buffered data after the connection has been invalidated.
- **Implementation**: `XpcConnection::nym-vpn-core/crates/nym-ipc/src/xpc/common.rs`

#### Scenario: NYM-VPN-SCE-01255 — Frame fits in the read buffer
- **WHEN** a 100-byte frame is available and the `ReadBuf` has at least 100 bytes remaining
- **THEN** the whole frame is copied and `poll_read` returns `Ready(Ok(()))`

#### Scenario: NYM-VPN-SCE-01256 — Frame exceeds remaining buffer capacity
- **WHEN** a 100-byte frame is available and the `ReadBuf` has 92 bytes remaining
- **THEN** the first 92 bytes are copied, the remaining 8 bytes are stored, and the next `poll_read` returns those 8 bytes first without touching the next frame

#### Scenario: NYM-VPN-SCE-01257 — No data is pending
- **WHEN** the carry-over buffer is empty and the inbound channel has no frame
- **THEN** `poll_read` returns `Pending` and registers the waker on the channel

#### Scenario: NYM-VPN-SCE-01258 — Inbound channel is closed
- **WHEN** the exported object has been released and the channel yields `None`
- **THEN** `poll_read` returns `Ready(Ok(()))` with no bytes written, signalling end of stream

### Requirement: NYM-VPN-REQ-00368 — Writing to an XpcConnection sends each buffer as one XPC message
The system SHALL implement `AsyncWrite` for `XpcConnection` by invoking the remote proxy's `write:` with an `NSData` copy of the entire buffer and reporting the full length as written, SHALL treat `poll_flush` as an immediate success, SHALL release the remote proxy on `poll_shutdown`, and SHALL report `ConnectionReset` from `poll_write`, `poll_flush`, and `poll_shutdown` once the connection's shutdown token has been cancelled.
- **Implementation**: `XpcConnection::nym-vpn-core/crates/nym-ipc/src/xpc/common.rs`

#### Scenario: NYM-VPN-SCE-01259 — Write on a live connection
- **WHEN** `poll_write` is called with `buf` of length `n` and the proxy is present
- **THEN** exactly one `write:` call is made with `n` bytes and `Ready(Ok(n))` is returned

#### Scenario: NYM-VPN-SCE-01260 — Write after invalidation
- **WHEN** the shutdown token has been cancelled before `poll_write`, `poll_flush`, or `poll_shutdown`
- **THEN** the proxy is dropped and `Ready(Err(io::ErrorKind::ConnectionReset))` is returned

#### Scenario: NYM-VPN-SCE-01261 — Write after local shutdown
- **WHEN** `poll_shutdown` has completed successfully and `poll_write` is called again on a non-invalidated connection
- **THEN** `Ready(Ok(0))` is returned and no XPC message is sent

### Requirement: NYM-VPN-REQ-00369 — XPC connections are served to tonic as pre-authenticated transports carrying peer credentials
The system SHALL expose the daemon side as a `Stream` of `std::io::Result<authentication::Transport>` where `Transport` is `XpcConnection`, SHALL hold a `DropGuard` on the `AuthenticationMaterial` shutdown token so that dropping the service stops the listener, SHALL wrap the stream in the crate's `AuthenticationLayer` with no authentication material because XPC code-signing already authenticates peers, and SHALL implement tonic `Connected` for `XpcConnection` with `ConnectInfo` of type `Option<PeerCredentials>`.
The daemon listener SHALL attach `PeerCredentials` to each accepted `XpcConnection`, taking `user_id` from the NSXPCConnection's `effectiveUserIdentifier` and setting `audit_session_id` to `Some` of its `auditSessionIdentifier`, and `connect_info()` SHALL return the stored peer credentials, or `None` when no credentials were attached.
- **Implementation**: `XpcService::nym-vpn-core/crates/nym-ipc/src/xpc/daemon.rs`
- **Implementation**: `XpcConnection::nym-vpn-core/crates/nym-ipc/src/xpc/common.rs`
- **Implementation**: `PeerCredentials::nym-vpn-core/crates/nym-ipc/src/lib.rs`
- **Implementation**: `ListenerDelegate::nym-vpn-core/crates/nym-ipc/src/xpc/daemon.rs`

#### Scenario: NYM-VPN-SCE-01262 — Daemon requests incoming connections
- **WHEN** `crate::server::create_incoming(_, auth_material)` runs on a macOS XPC build
- **THEN** it returns `authentication::incoming(XpcService::spawn(auth_material)?)`, a stream whose items are accepted `XpcConnection`s with no further authentication handshake

#### Scenario: NYM-VPN-SCE-01263 — Service is dropped
- **WHEN** the `XpcService` value is dropped
- **THEN** its drop guard cancels the shutdown token, the listener task exits, and no further connections are accepted

#### Scenario: NYM-VPN-SCE-01264 — tonic requests connection info
- **WHEN** tonic calls `connect_info()` on an `XpcConnection`
- **THEN** the connection's stored `Option<PeerCredentials>` is returned, which is `None` if no credentials were attached

#### Scenario: NYM-VPN-SCE-01639 — Daemon attaches peer credentials to an accepted connection
- **WHEN** the XPC listener delegate accepts a new connection
- **THEN** the forwarded `XpcConnection` carries `PeerCredentials` whose `user_id` is the connection's `effectiveUserIdentifier` and whose `audit_session_id` is `Some(auditSessionIdentifier)`
