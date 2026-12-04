package net.nymtech.nymvpn.manager.backend

import net.nymtech.nymvpn.manager.backend.model.ConnectionInfo
import net.nymtech.nymvpn.manager.backend.model.TunnelManagerState
import net.nymtech.vpn.backend.Tunnel
import nym_vpn_lib_types.ConnectingAddressKind
import nym_vpn_lib_types.EstablishConnectionState
import nym_vpn_lib_types.GatewayLightInfo
import nym_vpn_lib_types.TunnelType
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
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
		fun route(current: TunnelManagerState, kind: ConnectingAddressKind?, type: TunnelType = TunnelType.MIXNET) = VpnEventReducer.reduceConnectingRoute(current, kind, type)

		assertFalse(route(at(phase), null).routeLanded)

		val front = route(at(phase), ConnectingAddressKind.FRONT)
		assertEquals(ConnectingAddressKind.FRONT, front.connectingRoute)
		assertFalse(front.routeLanded)
		val laterStep = VpnEventReducer.reduceEstablishConnection(front, EstablishConnectionState.RESOLVING_API_ADDRESSES, null)
		assertEquals(ConnectingAddressKind.FRONT, laterStep.connectingRoute)
		assertFalse(laterStep.routeLanded)

		val throughMain = route(front, ConnectingAddressKind.MAIN)
		assertEquals(ConnectingAddressKind.FRONT, throughMain.connectingRoute)
		val relay = route(throughMain, ConnectingAddressKind.RELAY)
		assertEquals(ConnectingAddressKind.RELAY, relay.connectingRoute)
		assertEquals(ConnectingAddressKind.RELAY, route(relay, ConnectingAddressKind.FRONT).connectingRoute)
		assertNull(VpnEventReducer.reduceStateChanged(relay, Tunnel.State.EstablishingConnection).connectingRoute)

		val landed = route(throughMain, null)
		assertTrue(landed.routeLanded)
		assertNull(landed.connectingRoute)
		assertTrue(route(landed, null).routeLanded)

		val up = VpnEventReducer.reduceStateChanged(front, Tunnel.State.Up)
		assertTrue(up.routeLanded)
		assertNull(up.connectingRoute)

		val lateFront = route(at(lastStep), ConnectingAddressKind.FRONT)
		assertNull(lateFront.connectingRoute)
		assertFalse(VpnEventReducer.reduceStateChanged(lateFront, Tunnel.State.Up).routeLanded)

		val wgFront = route(at(registering), ConnectingAddressKind.FRONT, TunnelType.WIREGUARD)
		assertNull(wgFront.connectingRoute)
		assertFalse(VpnEventReducer.reduceStateChanged(wgFront, Tunnel.State.Up).routeLanded)
		val mixFront = route(at(registering), ConnectingAddressKind.FRONT)
		assertEquals(ConnectingAddressKind.FRONT, mixFront.connectingRoute)
		assertTrue(VpnEventReducer.reduceStateChanged(mixFront, Tunnel.State.Up).routeLanded)

		// no replay: a route ignored at registration stays gone when a later API-bound step arrives
		val rotated = VpnEventReducer.reduceEstablishConnection(wgFront, EstablishConnectionState.RESOLVING_API_ADDRESSES, null)
		assertNull(rotated.connectingRoute)
		assertFalse(rotated.routeLanded)

		assertEquals(ConnectingAddressKind.FRONT, route(start, ConnectingAddressKind.FRONT).connectingRoute)
		assertFalse(VpnEventReducer.reduceStateChanged(up, Tunnel.State.Disconnecting).routeLanded)
		assertFalse(VpnEventReducer.reduceStateChanged(start, Tunnel.State.Up).routeLanded)
	}
}
