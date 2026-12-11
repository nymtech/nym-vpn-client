package net.nymtech.nymvpn.ui.common.labels

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import net.nymtech.nymvpn.ui.theme.CustomTypography
import net.nymtech.nymvpn.ui.theme.LocalNymColors
import net.nymtech.nymvpn.ui.theme.NymVPNTheme
import net.nymtech.nymvpn.ui.theme.Theme

private val PillShape = RoundedCornerShape(12.dp)

/**
 * Label and value on one line. Clickable when [onClick] is set; Compose already
 * extends a small clickable's touch area to 48dp without changing its layout.
 */
@Composable
fun Pill(label: String, value: String, modifier: Modifier = Modifier, onClickLabel: String? = null, onClick: (() -> Unit)? = null) {
	Row(
		horizontalArrangement = Arrangement.spacedBy(6.dp),
		verticalAlignment = Alignment.CenterVertically,
		modifier = modifier
			.defaultMinSize(minHeight = 24.dp)
			.clip(PillShape)
			.background(LocalNymColors.current.pillFill)
			.then(
				if (onClick != null) {
					Modifier.clickable(role = Role.Button, onClickLabel = onClickLabel, onClick = onClick)
				} else {
					Modifier.semantics(mergeDescendants = true) {}
				},
			)
			.padding(horizontal = 10.dp),
	) {
		Text(text = label, style = CustomTypography.pillLabel, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
		Text(text = value, style = CustomTypography.pillValue, color = MaterialTheme.colorScheme.onSurface, maxLines = 1)
	}
}

@Preview(showBackground = true, backgroundColor = 0xFF0A0A0A)
@Composable
private fun PillDarkPreview() {
	NymVPNTheme(Theme.DARK_MODE) {
		Column(verticalArrangement = Arrangement.spacedBy(5.dp), modifier = Modifier.padding(16.dp)) {
			Pill(label = "Exit IP", value = "51.159.103.135")
			Pill(label = "Bridge", value = "QUIC", onClick = {})
		}
	}
}

@Preview(showBackground = true, backgroundColor = 0xFFD5D5D5)
@Composable
private fun PillLightPreview() {
	NymVPNTheme(Theme.LIGHT_MODE) {
		Pill(label = "Split tunnel", value = "3 apps", modifier = Modifier.padding(16.dp), onClick = {})
	}
}
