package net.nymtech.vpn.config

import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.mutablePreferencesOf
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ErrorReportsConsentTest {

	@Test
	fun `error reports are off until the user turns them on`() {
		assertFalse(emptyPreferences().errorReportsConsent())
	}

	@Test
	fun `a value stored by the old onboarding screen is not taken as consent`() {
		val prefs = mutablePreferencesOf(booleanPreferencesKey("ENV_SENTRY") to true)
		assertFalse(prefs.errorReportsConsent())
	}

	@Test
	fun `a new choice is kept`() {
		val prefs = mutablePreferencesOf(booleanPreferencesKey("ENV_SENTRY") to true)
		prefs.setErrorReportsConsent(true)
		assertTrue(prefs.errorReportsConsent())
		prefs.setErrorReportsConsent(false)
		assertFalse(prefs.errorReportsConsent())
	}
}
