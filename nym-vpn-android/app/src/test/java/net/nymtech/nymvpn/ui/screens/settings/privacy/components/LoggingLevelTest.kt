package net.nymtech.nymvpn.ui.screens.settings.privacy.components

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LoggingLevelTest {

	@Test
	fun from_readsEveryStoredCombination() {
		assertEquals(LoggingLevel.OFF, LoggingLevel.from(logsEnabled = false, debugEnabled = false))
		assertEquals(LoggingLevel.OFF, LoggingLevel.from(logsEnabled = false, debugEnabled = true))
		assertEquals(LoggingLevel.BASIC, LoggingLevel.from(logsEnabled = true, debugEnabled = false))
		assertEquals(LoggingLevel.DEBUG, LoggingLevel.from(logsEnabled = true, debugEnabled = true))
	}

	@Test
	fun from_readsBackWhatEachLevelWrites() {
		// What PrivacyViewModel.onLoggingLevelChange stores for each level once both writes land.
		LoggingLevel.entries.forEach { level ->
			val logsEnabled = level != LoggingLevel.OFF
			val debugEnabled = level == LoggingLevel.DEBUG
			assertEquals(level, LoggingLevel.from(logsEnabled, debugEnabled))
		}
	}

	@Test
	fun needsRestart_noNoteWhileTheCoreRunsAtTheChosenLevel() {
		assertFalse(LoggingLevel.DEBUG.needsRestart(debugLogActive = true))
		assertFalse(LoggingLevel.BASIC.needsRestart(debugLogActive = false))
		assertFalse(LoggingLevel.OFF.needsRestart(debugLogActive = false))
	}

	@Test
	fun needsRestart_noteWhenTheChoiceDiffersFromTheRunningCore() {
		// Debug to Basic: the core keeps logging at debug until the app restarts.
		assertTrue(LoggingLevel.BASIC.needsRestart(debugLogActive = true))
		assertTrue(LoggingLevel.OFF.needsRestart(debugLogActive = true))
		assertTrue(LoggingLevel.DEBUG.needsRestart(debugLogActive = false))
	}

	@Test
	fun needsRestart_noNoteBeforeTheCoreStarts() {
		// The placeholder config has no running level; the core will start at whatever is chosen.
		LoggingLevel.entries.forEach { assertFalse(it.needsRestart(debugLogActive = null)) }
	}
}
