package net.nymtech.nymvpn.ui.screens.main.components

import androidx.compose.ui.graphics.Color

/** One read-only fact for a corner of the home screen; [description] is what a screen reader says. */
data class HomeBubble(
	val label: String,
	val value: String,
	val description: String = "$label: $value",
	// the Session dot: mint means connected right now
	val dotColor: Color? = null,
	// exit load as 1..3 dots, never a danger colour
	val level: Int? = null,
)
