package net.nymtech.nymvpn

import net.nymtech.nymvpn.data.domain.Settings
import nym_vpn_lib_types.MixnetTrafficDefaults
import org.junit.Assert.assertEquals
import org.junit.Test

/** On device, as the core defaults come from the native library. */
class MixnetDefaultsTest {

	// the Default label comes from the core, Restore from the compiled defaults; a core bump must update both
	@Test
	fun compiledMixingDelayMatchesCore() {
		val coreDefault = MixnetTrafficDefaults().use { it.defaultMixingDelay().defaultValue }
		assertEquals(coreDefault.toLong(), Settings.MIXNET_CONFIG_DEFAULT.averagePacketDelay?.toLong())
	}
}
