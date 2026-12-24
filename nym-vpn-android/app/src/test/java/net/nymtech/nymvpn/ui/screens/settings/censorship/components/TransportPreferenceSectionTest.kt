package net.nymtech.nymvpn.ui.screens.settings.censorship.components

import nym_vpn_lib_types.BridgeMode
import nym_vpn_lib_types.BridgeTransport
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TransportPreferenceSectionTest {
	@Test
	fun `the picker shows while bridges are always on`() {
		assertTrue(showsTransportPreference(BridgeMode.ON, null))
		assertTrue(showsTransportPreference(BridgeMode.ON, BridgeTransport.TLS))
	}

	@Test
	fun `Auto hides the picker unless a transport is pinned`() {
		assertFalse(showsTransportPreference(BridgeMode.AUTO, null))
		assertTrue(showsTransportPreference(BridgeMode.AUTO, BridgeTransport.TLS))
	}

	@Test
	fun `Off hides the picker even with a pin`() {
		assertFalse(showsTransportPreference(BridgeMode.OFF, null))
		assertFalse(showsTransportPreference(BridgeMode.OFF, BridgeTransport.TLS))
	}
}
