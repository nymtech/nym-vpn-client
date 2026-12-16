package net.nymtech.nymvpn.ui.screens.details.components

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.screens.main.profiles.Profile
import net.nymtech.nymvpn.ui.screens.main.panel.NodeSelectionType
import net.nymtech.nymvpn.ui.theme.iconSize
import net.nymtech.nymvpn.util.extensions.getFlagImageVectorByName

@Composable
fun CountryFlag(countryCode: String?, size: Dp = iconSize, selectionType: NodeSelectionType = NodeSelectionType.NODE, tint: Color = MaterialTheme.colorScheme.onBackground) {
	val context = LocalContext.current
	val (painter, description, colorFilter) = if (LocalInspectionMode.current) {
		Triple(
			painterResource(R.drawable.flag_ua),
			"Unknown Country",
			null,
		)
	} else {
		countryCode?.let { code ->
			Triple(
				painterResource(id = context.getFlagImageVectorByName(code)),
				stringResource(R.string.country_flag, code),
				null,
			)
		} ?: when (selectionType) {
			NodeSelectionType.SAFEST -> Triple(
				painterResource(Profile.SAFEST.icon),
				stringResource(Profile.SAFEST.titleRes),
				ColorFilter.tint(tint),
			)
			NodeSelectionType.MOST_PRIVATE -> Triple(
				painterResource(Profile.MOST_PRIVATE.icon),
				stringResource(Profile.MOST_PRIVATE.titleRes),
				ColorFilter.tint(tint),
			)
			NodeSelectionType.FASTEST -> Triple(
				painterResource(Profile.FASTEST.icon),
				stringResource(Profile.FASTEST.titleRes),
				ColorFilter.tint(tint),
			)
			NodeSelectionType.RANDOM -> Triple(
				painterResource(Profile.RANDOM.icon),
				stringResource(Profile.RANDOM.titleRes),
				ColorFilter.tint(tint),
			)
			NodeSelectionType.RESTRICTED -> Triple(
				painterResource(Profile.RESTRICTED.icon),
				stringResource(Profile.RESTRICTED.titleRes),
				ColorFilter.tint(tint),
			)
			NodeSelectionType.NODE -> Triple(
				painterResource(R.drawable.faq),
				stringResource(R.string.unknown),
				ColorFilter.tint(tint),
			)
		}
	}

	Image(
		painter,
		description,
		modifier = Modifier.size(size),
		colorFilter = colorFilter,
	)
}
