package net.nymtech.nymvpn.ui.common.buttons

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import net.nymtech.nymvpn.R

// "Scan QR code" with its icon, as in the designs and on iOS
@Composable
fun ScanQrCodeLabel() {
	Row(verticalAlignment = Alignment.CenterVertically) {
		Icon(
			imageVector = Icons.Outlined.QrCodeScanner,
			contentDescription = null,
			tint = MaterialTheme.colorScheme.onPrimaryContainer,
			modifier = Modifier.size(20.dp),
		)
		Spacer(Modifier.width(8.dp))
		Text(
			stringResource(R.string.auth_welcome_scan_button),
			style = MaterialTheme.typography.titleMedium,
			color = MaterialTheme.colorScheme.onPrimaryContainer,
		)
	}
}
