package net.nymtech.nymvpn.ui.screens.account.plan

import android.content.res.Configuration
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.fadeIn
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Campaign
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.res.vectorResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import net.nymtech.billing.model.ProductData
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.manager.billing.TrialEligibility
import net.nymtech.nymvpn.manager.billing.isEligible
import net.nymtech.nymvpn.manager.billing.isPlayDistribution
import net.nymtech.nymvpn.ui.AppUiState
import net.nymtech.nymvpn.ui.AppViewModel
import net.nymtech.nymvpn.ui.Route
import net.nymtech.nymvpn.ui.common.buttons.MainStyledButton
import net.nymtech.nymvpn.ui.common.buttons.OutlineStyledButton
import net.nymtech.nymvpn.ui.common.deviceauth.DeviceAuthAction
import net.nymtech.nymvpn.ui.common.deviceauth.rememberDeviceAuth
import net.nymtech.nymvpn.ui.common.navigation.LocalNavController
import net.nymtech.nymvpn.ui.common.snackbar.SnackbarController
import net.nymtech.nymvpn.ui.screens.account.info.AutologinState
import net.nymtech.nymvpn.ui.screens.account.info.modal.AutologinLoadingDialog
import net.nymtech.nymvpn.ui.screens.account.info.modal.PinCodeDialog
import net.nymtech.nymvpn.ui.screens.account.plan.components.SubscriptionBottomSheet
import net.nymtech.nymvpn.ui.screens.scan.RedeemCodeSheet
import net.nymtech.nymvpn.ui.theme.LocalNymColors
import net.nymtech.nymvpn.ui.theme.NymVPNTheme
import net.nymtech.nymvpn.ui.theme.Theme
import net.nymtech.nymvpn.util.StringValue
import net.nymtech.nymvpn.util.extensions.scaledHeight
import net.nymtech.nymvpn.util.extensions.scaledWidth
import net.nymtech.qrscanner.isQrCameraAvailable
import nym_vpn_lib_types.DeeplinkKind

@Composable
fun SelectPlanScreen(appUiState: AppUiState, appViewModel: AppViewModel, viewModel: SelectPlanViewModel = hiltViewModel()) {
	val uiState by viewModel.uiState.collectAsStateWithLifecycle()
	val autologinState by appViewModel.autologinState.collectAsStateWithLifecycle()
	var showSheet by remember { mutableStateOf(false) }
	val navController = LocalNavController.current
	val context = LocalContext.current
	val cameraAvailable = remember(context) { isQrCameraAvailable(context) }
	var showRedeemCodeSheet by rememberSaveable { mutableStateOf(false) }
	val deviceAuth = rememberDeviceAuth { action, cryptoObject ->
		if (action == DeviceAuthAction.GET_SUBSCRIPTION || action == DeviceAuthAction.RENEW_SUBSCRIPTION) {
			appViewModel.fetchAutologin(DeeplinkKind.AUTOLOGIN_RENEW, cryptoObject)
		}
	}
	val checkoutAuthAction = if (appUiState.subscription?.isExpiredPlan == true) {
		DeviceAuthAction.RENEW_SUBSCRIPTION
	} else {
		DeviceAuthAction.GET_SUBSCRIPTION
	}

	when (val autologin = autologinState) {
		is AutologinState.Loading -> AutologinLoadingDialog(onCancel = appViewModel::cancelAutologin)
		is AutologinState.PinReady -> PinCodeDialog(
			pinCode = autologin.pinCode,
			url = autologin.url,
			onDismiss = appViewModel::dismissAutologin,
		)
		is AutologinState.Error -> {
			SnackbarController.showMessage(StringValue.StringResource(R.string.account_info_autologin_error))
		}
		AutologinState.Idle -> {}
	}

	LaunchedEffect(Unit) {
		viewModel.events.collect { event ->
			when (event) {
				SelectPlanEvent.ShowPlans -> showSheet = true
				SelectPlanEvent.BillingUnavailable ->
					SnackbarController.showMessage(StringValue.StringResource(R.string.select_plan_billing_unavailable))
			}
		}
	}

	SelectPlanScreen(
		products = uiState.subscriptions,
		trialEligibility = uiState.trialEligibility,
		benefitsResolved = uiState.benefitsResolved,
		benefitsTrialDays = uiState.benefitsTrialDays,
		showSheet = showSheet,
		isConnectingBilling = uiState.isConnectingBilling,
		onSelectPlanButtonClick = {
			when {
				viewModel.isBillingAvailable() -> {
					viewModel.fetchSubscriptions()
					showSheet = true
				}
				isPlayDistribution -> viewModel.connectBilling()
				else -> deviceAuth.request(checkoutAuthAction)
			}
		},
		onDismissSheet = { showSheet = false },
		onSelectSubscription = { product ->
			showSheet = false
			navController.navigate(Route.Payment(product.id, trialEligible = uiState.trialEligibility.isEligible))
		},
		onScanCodeClick = {
			if (cameraAvailable) navController.navigate(Route.QrScan()) else showRedeemCodeSheet = true
		},
	)

	if (showRedeemCodeSheet) {
		RedeemCodeSheet(accountStored = true, onDismiss = { showRedeemCodeSheet = false })
	}
}

@Composable
private fun FilledProgressBar4(modifier: Modifier = Modifier) {
	Row(
		modifier = modifier
			.fillMaxWidth()
			.height(4.dp),
		horizontalArrangement = Arrangement.spacedBy(4.dp),
	) {
		repeat(4) {
			Box(
				modifier = Modifier
					.weight(1f)
					.fillMaxHeight()
					.background(
						MaterialTheme.colorScheme.primary,
						shape = RoundedCornerShape(4.dp),
					),
			)
		}
	}
}

@Composable
fun SelectPlanScreen(
	products: List<ProductData> = emptyList(),
	trialEligibility: TrialEligibility,
	benefitsResolved: Boolean,
	benefitsTrialDays: Int?,
	showSheet: Boolean = false,
	isConnectingBilling: Boolean = false,
	onSelectPlanButtonClick: () -> Unit,
	onDismissSheet: () -> Unit,
	onSelectSubscription: (ProductData) -> Unit,
	onScanCodeClick: () -> Unit = {},
) {
	val padding = WindowInsets.systemBars.asPaddingValues()
	Column(
		modifier = Modifier
			.fillMaxSize()
			.background(MaterialTheme.colorScheme.background)
			.padding(horizontal = 16.dp.scaledWidth())
			.padding(bottom = padding.calculateBottomPadding()),
		horizontalAlignment = Alignment.CenterHorizontally,
	) {
		FilledProgressBar4(
			modifier = Modifier.padding(top = 8.dp, bottom = 24.dp),
		)

		// Shown once resolved: the block is centred, so a late trial row would shift the icon and title.
		Box(
			contentAlignment = Alignment.Center,
			modifier = Modifier
				.padding(vertical = 24.dp.scaledHeight())
				.weight(1f),
		) {
			if (!benefitsResolved) {
				CircularProgressIndicator(
					modifier = Modifier.size(24.dp),
					strokeWidth = 2.dp,
				)
			}
			// Fully qualified to avoid the ColumnScope overload.
			androidx.compose.animation.AnimatedVisibility(visible = benefitsResolved, enter = fadeIn(), exit = ExitTransition.None) {
				SelectPlanBenefits(trialDays = benefitsTrialDays)
			}
		}
		Column(
			horizontalAlignment = Alignment.CenterHorizontally,
			verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.Bottom),
			modifier = Modifier.padding(vertical = 24.dp.scaledHeight()),
		) {
			MainStyledButton(
				onClick = onSelectPlanButtonClick,
				content = {
					if (isConnectingBilling) {
						val label = stringResource(R.string.select_plan_button)
						CircularProgressIndicator(
							modifier = Modifier
								.size(24.dp)
								.semantics { contentDescription = label },
							color = MaterialTheme.colorScheme.onPrimary,
							strokeWidth = 2.dp,
						)
					} else {
						Text(
							stringResource(R.string.select_plan_button),
							style = MaterialTheme.typography.titleMedium,
						)
					}
				},
				modifier = Modifier
					.fillMaxWidth()
					.height(56.dp.scaledHeight()),
				shape = RoundedCornerShape(12.dp),
			)
			OutlineStyledButton(
				onClick = onScanCodeClick,
				content = {
					Row(
						horizontalArrangement = Arrangement.spacedBy(8.dp),
						verticalAlignment = Alignment.CenterVertically,
					) {
						Icon(
							imageVector = Icons.Outlined.QrCodeScanner,
							contentDescription = null,
							tint = MaterialTheme.colorScheme.onPrimaryContainer,
						)
						Text(
							stringResource(R.string.auth_welcome_scan_button),
							style = MaterialTheme.typography.titleMedium,
							color = MaterialTheme.colorScheme.onPrimaryContainer,
						)
					}
				},
				modifier = Modifier
					.fillMaxWidth()
					.height(56.dp.scaledHeight()),
				shape = RoundedCornerShape(12.dp),
			)
		}
	}

	if (showSheet && products.isNotEmpty()) {
		SubscriptionBottomSheet(
			products = products,
			trialEligibility = trialEligibility,
			onDismiss = onDismissSheet,
			onSelect = onSelectSubscription,
		)
	}
}

@Composable
private fun SelectPlanBenefits(trialDays: Int?) {
	Column(
		horizontalAlignment = Alignment.CenterHorizontally,
		verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
	) {
		val nymColors = LocalNymColors.current
		Box(
			modifier = Modifier
				.border(width = 1.dp, color = nymColors.iconBorder, shape = RoundedCornerShape(size = 8.dp))
				.background(color = nymColors.iconBackground, shape = RoundedCornerShape(size = 8.dp))
				.padding(start = 12.dp, top = 12.dp, end = 12.dp, bottom = 12.dp),
			contentAlignment = Alignment.Center,
		) {
			Image(
				painter = rememberVectorPainter(Icons.Rounded.Check),
				contentDescription = null,
				modifier = Modifier
					.clip(CircleShape)
					.background(MaterialTheme.colorScheme.primary)
					.size(40.dp)
					.padding(4.dp),
			)
		}
		Text(
			text = stringResource(R.string.select_plan_title),
			style = MaterialTheme.typography.headlineSmall,
			color = MaterialTheme.colorScheme.onPrimaryContainer,
		)

		Column(
			verticalArrangement = Arrangement.spacedBy(18.dp, Alignment.CenterVertically),
			modifier = Modifier.padding(horizontal = 52.dp).fillMaxWidth(),
		) {
			if (trialDays != null) {
				Row {
					Icon(
						imageVector = ImageVector.vectorResource(R.drawable.ic_gift),
						contentDescription = null,
						tint = MaterialTheme.colorScheme.primary,
						modifier = Modifier.size(16.dp),
					)
					Spacer(Modifier.width(8.dp))
					Text(
						text = pluralStringResource(R.plurals.select_plan_free_trial_days, trialDays, trialDays),
						style = MaterialTheme.typography.bodyMedium,
						color = MaterialTheme.colorScheme.onPrimaryContainer,
					)
				}
			}
			Row {
				Icon(
					painter = rememberVectorPainter(Icons.Filled.VerifiedUser),
					contentDescription = null,
					tint = MaterialTheme.colorScheme.primary,
					modifier = Modifier.size(16.dp),
				)
				Spacer(Modifier.width(8.dp))
				Text(
					text = stringResource(R.string.select_plan_line_1),
					style = MaterialTheme.typography.bodyMedium,
					color = MaterialTheme.colorScheme.onPrimaryContainer,
				)
			}
			Row {
				Icon(
					painter = rememberVectorPainter(Icons.Filled.Campaign),
					contentDescription = null,
					tint = MaterialTheme.colorScheme.primary,
					modifier = Modifier.size(16.dp),
				)
				Spacer(Modifier.width(8.dp))
				Text(
					text = stringResource(R.string.select_plan_line_2),
					style = MaterialTheme.typography.bodyMedium,
					color = MaterialTheme.colorScheme.onPrimaryContainer,
				)
			}
			Row {
				Icon(
					painter = painterResource(R.drawable.ic_chat_error),
					contentDescription = null,
					tint = MaterialTheme.colorScheme.primary,
					modifier = Modifier.size(16.dp),
				)
				Spacer(Modifier.width(8.dp))
				Text(
					text = stringResource(R.string.select_plan_line_3),
					style = MaterialTheme.typography.bodyMedium,
					color = MaterialTheme.colorScheme.onPrimaryContainer,
				)
			}
		}
	}
}

@Composable
@Preview(uiMode = Configuration.UI_MODE_NIGHT_YES)
internal fun PreviewSelectPlanScreen() {
	NymVPNTheme(Theme.default()) {
		val mockProducts = listOf(
			object : ProductData {
				override val id = "1"
				override val name = "Monthly Plan"
				override val price = "$4.99 / month"
				override val freeTrialDays = null
				override val priceAmountMicros = null
				override val priceCurrencyCode = null
			},
			object : ProductData {
				override val id = "2"
				override val name = "Yearly Plan"
				override val price = "$49.99 / year"
				override val freeTrialDays = null
				override val priceAmountMicros = null
				override val priceCurrencyCode = null
			},
		)
		SelectPlanScreen(
			products = mockProducts,
			trialEligibility = TrialEligibility.Resolved(eligible = true),
			benefitsResolved = true,
			benefitsTrialDays = 7,
			onSelectPlanButtonClick = {},
			onSelectSubscription = {},
			onDismissSheet = {},
		)
	}
}
