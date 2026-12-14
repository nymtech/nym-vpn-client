package net.nymtech.nymvpn.manager.backend

import net.nymtech.nymvpn.manager.backend.model.ConnectionInfo
import net.nymtech.nymvpn.manager.backend.model.RouteStatus
import net.nymtech.nymvpn.manager.backend.model.TunnelManagerState
import net.nymtech.vpn.backend.Tunnel
import nym_vpn_lib_types.ApiRoute
import nym_vpn_lib_types.EstablishConnectionState
import nym_vpn_lib_types.GatewayLightInfo
import nym_vpn_lib_types.TunnelType
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class VpnEventReducerTest {

	private fun gateway(id: String) = GatewayLightInfo(id, "FR")

	private fun info(connectedAt: Long?) = ConnectionInfo(gateway("entry"), gateway("exit"), connectedAt, null)

	@Test
	fun establishConnection_preservesSessionStart() {
		val current = TunnelManagerState(tunnelState = Tunnel.State.EstablishingConnection, connectionData = info(1000L))

		val next = VpnEventReducer.reduceEstablishConnection(current, EstablishConnectionState.RESOLVING_API_ADDRESSES, info(null))

		assertEquals(1000L, next.connectionData?.connectedAt)
	}

	@Test
	fun establishConnection_withoutEventData_keepsPreviousConnectionData() {
		val current = TunnelManagerState(tunnelState = Tunnel.State.EstablishingConnection, connectionData = info(1000L))

		val next = VpnEventReducer.reduceEstablishConnection(current, EstablishConnectionState.RESOLVING_API_ADDRESSES, null)

		assertEquals(1000L, next.connectionData?.connectedAt)
	}

	@Test
	fun connected_preservesSessionStartAcrossOfflineReconnect() {
		// Offline auto-reconnect does not set isRestarting; the session start must survive anyway
		val current = TunnelManagerState(tunnelState = Tunnel.State.Up, connectionData = info(1000L), isRestarting = false)

		val next = VpnEventReducer.reduceConnected(current, info(2000L))

		assertEquals(1000L, next.connectionData?.connectedAt)
	}

	@Test
	fun connected_withoutEventData_keepsPreviousConnectionData() {
		val current = TunnelManagerState(tunnelState = Tunnel.State.Up, connectionData = info(1000L))

		val next = VpnEventReducer.reduceConnected(current, null)

		assertEquals(1000L, next.connectionData?.connectedAt)
	}

	@Test
	fun connected_freshSession_usesNewConnectedAt() {
		val current = TunnelManagerState(tunnelState = Tunnel.State.Up, connectionData = null)

		val next = VpnEventReducer.reduceConnected(current, info(2000L))

		assertEquals(2000L, next.connectionData?.connectedAt)
	}

	@Test
	fun stateChangedDown_clearsConnectionData() {
		val current = TunnelManagerState(tunnelState = Tunnel.State.Up, connectionData = info(1000L))

		val next = VpnEventReducer.reduceStateChanged(current, Tunnel.State.Down)

		assertNull(next.connectionData)
	}

	@Test
	fun connectingRoute_isJudgedOnceAtEventTimeLandsAndResets() {
		val phase = EstablishConnectionState.AWAITING_ACCOUNT_READINESS
		val lastStep = EstablishConnectionState.CONNECTING_TUNNEL
		val registering = EstablishConnectionState.REGISTERING_WITH_GATEWAYS
		val start = TunnelManagerState(tunnelState = Tunnel.State.EstablishingConnection)
		fun at(step: EstablishConnectionState) = VpnEventReducer.reduceEstablishConnection(start, step, null)
		fun route(current: TunnelManagerState, kind: ApiRoute?, type: TunnelType = TunnelType.MIXNET) = VpnEventReducer.reduceConnectingRoute(current, kind, type)

		assertNull(route(at(phase), null).routeStatus)

		val front = route(at(phase), ApiRoute.FRONT)
		assertEquals(RouteStatus.FRONT, front.routeStatus)
		val laterStep = VpnEventReducer.reduceEstablishConnection(front, EstablishConnectionState.RESOLVING_API_ADDRESSES, null)
		assertEquals(RouteStatus.FRONT, laterStep.routeStatus)

		val throughDirect = route(front, ApiRoute.DIRECT)
		assertEquals(RouteStatus.FRONT, throughDirect.routeStatus)
		val relay = route(throughDirect, ApiRoute.RELAY)
		assertEquals(RouteStatus.RELAY, relay.routeStatus)
		assertEquals(RouteStatus.RELAY, route(relay, ApiRoute.FRONT).routeStatus)
		assertNull(VpnEventReducer.reduceStateChanged(relay, Tunnel.State.EstablishingConnection).routeStatus)

		val landed = route(throughDirect, null)
		assertEquals(RouteStatus.LANDED, landed.routeStatus)
		assertEquals(RouteStatus.LANDED, route(landed, null).routeStatus)
		assertEquals(RouteStatus.FRONT, route(landed, ApiRoute.FRONT).routeStatus)

		val up = VpnEventReducer.reduceStateChanged(front, Tunnel.State.Up)
		assertEquals(RouteStatus.LANDED, up.routeStatus)

		val lateFront = route(at(lastStep), ApiRoute.FRONT)
		assertNull(lateFront.routeStatus)
		assertNull(VpnEventReducer.reduceStateChanged(lateFront, Tunnel.State.Up).routeStatus)

		val wgFront = route(at(registering), ApiRoute.FRONT, TunnelType.WIREGUARD)
		assertNull(wgFront.routeStatus)
		assertNull(VpnEventReducer.reduceStateChanged(wgFront, Tunnel.State.Up).routeStatus)
		val mixFront = route(at(registering), ApiRoute.FRONT)
		assertEquals(RouteStatus.FRONT, mixFront.routeStatus)
		assertEquals(RouteStatus.LANDED, VpnEventReducer.reduceStateChanged(mixFront, Tunnel.State.Up).routeStatus)

		// no replay: a route ignored at registration stays gone when a later API-bound step arrives
		val rotated = VpnEventReducer.reduceEstablishConnection(wgFront, EstablishConnectionState.RESOLVING_API_ADDRESSES, null)
		assertNull(rotated.routeStatus)

		assertEquals(RouteStatus.FRONT, route(start, ApiRoute.FRONT).routeStatus)
		assertNull(VpnEventReducer.reduceStateChanged(up, Tunnel.State.Disconnecting).routeStatus)
		assertNull(VpnEventReducer.reduceStateChanged(start, Tunnel.State.Up).routeStatus)

		val direct = route(start, ApiRoute.DIRECT)
		assertNull(route(direct, null).routeStatus)
		assertNull(VpnEventReducer.reduceStateChanged(direct, Tunnel.State.Up).routeStatus)
	}
}
