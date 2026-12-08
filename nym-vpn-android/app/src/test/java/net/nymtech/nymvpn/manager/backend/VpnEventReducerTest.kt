package net.nymtech.nymvpn.manager.backend

import net.nymtech.nymvpn.manager.backend.model.ConnectionInfo
import net.nymtech.nymvpn.manager.backend.model.TunnelManagerState
import net.nymtech.vpn.backend.Tunnel
import nym_vpn_lib_types.EstablishConnectionState
import nym_vpn_lib_types.GatewayLightInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class VpnEventReducerTest {

	private fun gateway(id: String) = GatewayLightInfo(id, "FR")

	private fun info(connectedAt: Long?, exit: String = "exit") = ConnectionInfo(gateway("entry"), gateway(exit), connectedAt, null)

	// A connection that has already seen a Connected event on these nodes.
	private fun connectedInfo(connectedAt: Long, sessionStartedAt: Long = connectedAt, exit: String = "exit") =
		info(connectedAt, exit).copy(sessionStartedAt = sessionStartedAt, connectedNodeKey = "entry|$exit")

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
	fun connected_sameNodes_preservesNodeTimeAndSessionAcrossOfflineReconnect() {
		// Offline auto-reconnect does not set isRestarting; both times must survive anyway
		val current = TunnelManagerState(tunnelState = Tunnel.State.Up, connectionData = connectedInfo(1000L), isRestarting = false)

		val next = VpnEventReducer.reduceConnected(current, info(2000L))

		assertEquals(1000L, next.connectionData?.connectedAt)
		assertEquals(1000L, next.connectionData?.sessionStartedAt)
	}

	@Test
	fun connected_newExitNode_restartsNodeTimeAndKeepsSession() {
		val current = TunnelManagerState(tunnelState = Tunnel.State.Up, connectionData = connectedInfo(1000L))

		val next = VpnEventReducer.reduceConnected(current, info(2000L, exit = "exit-2"))

		assertEquals(2000L, next.connectionData?.connectedAt)
		assertEquals(1000L, next.connectionData?.sessionStartedAt)
		assertEquals("entry|exit-2", next.connectionData?.connectedNodeKey)
	}

	@Test
	fun establishThenConnected_onNewNode_restartsNodeTime() {
		// The reconnect walks EstablishConnection (already naming the new node) before Connected
		val up = TunnelManagerState(tunnelState = Tunnel.State.Up, connectionData = connectedInfo(1000L))
		val establishing = VpnEventReducer.reduceEstablishConnection(up, EstablishConnectionState.RESOLVING_API_ADDRESSES, info(null, exit = "exit-2"))

		val next = VpnEventReducer.reduceConnected(establishing, info(3000L, exit = "exit-2"))

		assertEquals(3000L, next.connectionData?.connectedAt)
		assertEquals(1000L, next.connectionData?.sessionStartedAt)
	}

	@Test
	fun connected_afterTwoNodeChanges_sessionStillFromFirstConnect() {
		val first = VpnEventReducer.reduceConnected(TunnelManagerState(tunnelState = Tunnel.State.Up), info(1000L))
		val second = VpnEventReducer.reduceConnected(first, info(2000L, exit = "exit-2"))
		val third = VpnEventReducer.reduceConnected(second, info(3000L, exit = "exit-3"))

		assertEquals(3000L, third.connectionData?.connectedAt)
		assertEquals(1000L, third.connectionData?.sessionStartedAt)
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
		assertEquals(2000L, next.connectionData?.sessionStartedAt)
	}

	@Test
	fun stateChangedDown_clearsConnectionData() {
		val current = TunnelManagerState(tunnelState = Tunnel.State.Up, connectionData = info(1000L))

		val next = VpnEventReducer.reduceStateChanged(current, Tunnel.State.Down)

		assertNull(next.connectionData)
	}
}
