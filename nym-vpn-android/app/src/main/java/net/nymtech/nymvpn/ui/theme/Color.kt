package net.nymtech.nymvpn.ui.theme

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

internal object DarkSchemeBaseColors {
	val primary = Color(0xFF5BF0A0)
	val onPrimary = Color(0xFF0A0A0A)

	val primaryContainer = Color(0xFF2E2E2E)
	val onPrimaryContainer = Color(0xFFFFFFFF)
	val secondary = Color(0xFFB0ADB6)
	val onSecondary = Color(0xFF1C1B1F)
	val tertiary = Color(0xFF76FFB1)
	val background = Color(0xFF0A0A0A)
	val onBackground = Color(0xFFAEACB1)
	val surface = Color(0xFF1D1D1F)
	val onSurface = Color(0xFFAEACB1)
	val surfaceVariant = Color(0xFF050505)
	val onSurfaceVariant = Color(0xFF8B8B90)
	val inverseSurface = Color(0xFFEEEEEE)
	val error = Color(0xFFFF4444)
	val errorContainer = Color(0xFFCD2C3C)
	val onErrorContainer = Color(0xFFFFFFFF)
	val outline = Color(0xFF66656A)
}

internal object LightSchemeBaseColors {
	val primary = Color(0xFF1A9B61)
	val onPrimary = Color(0xFFFFFFFF)

	val primaryContainer = Color(0xFFFFFFFF)
	val onPrimaryContainer = Color(0xFF111111)
	val secondary = Color(0xFFB0ADB6)
	val onSecondary = Color(0xFF1C1B1F)
	val tertiary = Color(0xFF28C96C)
	val background = Color(0xFFD5D5D5)
	val onBackground = Color(0xFF8A8990)
	val surface = Color(0xFFF6F6F7)
	val onSurface = Color(0xFF6A7282)
	val surfaceVariant = Color(0xBFEDEDEE)
	val onSurfaceVariant = Color(0xFF8B8B90)
	val inverseSurface = Color(0xFFEEEEEE)
	val error = Color(0xFFFF4444)
	val errorContainer = Color(0xFFCD2C3C)
	val onErrorContainer = Color(0xFFFFFFFF)
	val outline = Color(0xFF66656A)
}

@Immutable
data class NymColors(
	val warning: Color = Color.Unspecified,
	val iconBorder: Color = Color.Unspecified,
	val iconBackground: Color = Color.Unspecified,
	val buttonErrorBorder: Color = Color.Unspecified,
	val buttonErrorText: Color = Color.Unspecified,
	val navBarTitleBackground: Color = Color.Unspecified,
	val navBarIconTint: Color = Color.Unspecified,
	val switchBackground: Color = Color.Unspecified,
	val warningBackground: Color = Color.Unspecified,
	val favorite: Color = Color.Unspecified,
	val markerConnecting: Color = Color.Unspecified,
	val markerTrack: Color = Color.Unspecified,
	val markerError: Color = Color.Unspecified,
	val pillFill: Color = Color.Unspecified,
)

val DarkNymColors = NymColors(
	warning = Color(0xFFFFCC33),
	iconBorder = Color(0x405BF0A0),
	iconBackground = Color(0x265BF0A0),
	buttonErrorBorder = Color(0x99FF4444),
	buttonErrorText = Color(0xFFE73E14),
	navBarTitleBackground = Color(0xFF090909),
	navBarIconTint = Color(0xFFAEACB1),
	switchBackground = Color(0xFF66656A),
	warningBackground = Color(0x1AFFCC33),
	favorite = Color(0xFFFFB400),
	markerConnecting = Color(0xFFF4B940),
	markerTrack = Color(0x26FFFFFF),
	markerError = Color(0xFFE73E14),
	pillFill = Color(0xFF211F26),
)

val LightNymColors = NymColors(
	warning = Color(0xFFFFCC33),
	iconBorder = Color(0x401A9B61),
	iconBackground = Color(0x261A9B61),
	buttonErrorBorder = Color(0x99FF4444),
	buttonErrorText = Color(0xFFE73E14),
	navBarTitleBackground = Color(0xFFFFFFFF),
	navBarIconTint = Color(0xFF111111),
	switchBackground = Color(0xFFD5D5D5),
	warningBackground = Color(0xB3634A00),
	favorite = Color(0xFFFFB400),
	markerConnecting = Color(0xFF9A5B00),
	markerTrack = Color(0x1F0A0A0A),
	markerError = Color(0xFFE73E14),
	pillFill = Color(0xFFE8E8EA),
)

val LocalNymColors = staticCompositionLocalOf { DarkNymColors }
