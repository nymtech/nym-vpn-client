package net.nymtech.nymvpn.ui.screens.main.components

import android.content.Context
import android.provider.Settings
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlinx.coroutines.delay
import net.nymtech.nymvpn.R
import net.nymtech.nymvpn.ui.model.ConnectionState
import net.nymtech.nymvpn.ui.theme.LocalNymColors
import net.nymtech.nymvpn.ui.theme.NymVPNTheme
import net.nymtech.nymvpn.ui.theme.Theme
import net.nymtech.nymvpn.util.StringValue
import net.nymtech.vpn.backend.Tunnel
import nym_vpn_lib_types.ErrorStateReason

@Composable
fun ConnectionStatus(connectionState: ConnectionState, lockdown: Boolean, vpnMode: Tunnel.Mode, connectionTime: String? = null, routeLanded: Boolean = false, modifier: Modifier = Modifier) {
	val context = LocalContext.current
	val resumes = rememberResumeCount()
	val animationsOff = remember(context, resumes) { areAnimationsOff(context) }
	// blocked: a live session waiting for the network while the system holds traffic
	val isBlocked = connectionState == ConnectionState.WaitingForConnection && lockdown
	val isConnected = connectionState == ConnectionState.Connected
	// on a mode switch vpnMode changes at once, but the tunnel runs in the old mode until it has
	// disconnected, so the face and label keep that mode until the new connection starts
	val holdsFaceMode = isConnected || connectionState == ConnectionState.Disconnecting
	val heldFaceMode = remember(holdsFaceMode) { vpnMode }
	val faceMode = if (holdsFaceMode) heldFaceMode else vpnMode

	Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = modifier) {
		Box(contentAlignment = Alignment.Center) {
			ConnectionRings(connectionState = connectionState, isBlocked = isBlocked, vpnMode = vpnMode, animationsOff = animationsOff)
			MarkerFace(
				vpnMode = faceMode,
				lit = isConnected,
				playing = isConnected && !animationsOff,
				litColor = MaterialTheme.colorScheme.onPrimaryContainer,
				unlitColor = LocalNymColors.current.markerTrack,
				modifier = Modifier.size(FACE_SIZE.dp),
			)
		}
		ConnectionStatusText(connectionState = connectionState, isBlocked = isBlocked, vpnMode = faceMode, connectionTime = connectionTime, routeLanded = routeLanded, animationsOff = animationsOff)
	}
}

// both lines always take space, so the rings never move
@Composable
private fun ConnectionStatusText(connectionState: ConnectionState, isBlocked: Boolean, vpnMode: Tunnel.Mode, connectionTime: String?, routeLanded: Boolean, animationsOff: Boolean) {
	val context = LocalContext.current
	val notProtectedLabel = stringResource(R.string.connection_status_not_protected)
	val label = when (connectionState) {
		ConnectionState.Connected -> stringResource(if (vpnMode.isTwoHop()) R.string.connection_status_fast_mode else R.string.connection_status_anonymous)
		is ConnectionState.Connecting -> connectionState.label.asString(context)
		is ConnectionState.Error, is ConnectionState.StartFailure -> stringResource(R.string.connection_failed)
		ConnectionState.Disconnecting -> stringResource(R.string.disconnecting)
		ConnectionState.WaitingForConnection -> if (isBlocked) stringResource(R.string.connection_status_blocked) else notProtectedLabel
		ConnectionState.Disconnected, ConnectionState.Offline -> notProtectedLabel
	}
	val offlineCaption = when (connectionState) {
		ConnectionState.WaitingForConnection -> stringResource(if (isBlocked) R.string.connection_status_blocked_action else R.string.connection_status_offline_reconnect)
		ConnectionState.Offline -> stringResource(R.string.connection_status_no_internet)
		else -> null
	}
	val connecting = connectionState as? ConnectionState.Connecting
	val landedWhenConnected = connectionState == ConnectionState.Connected && routeLanded
	var landedExpired by rememberSaveable(landedWhenConnected) { mutableStateOf(false) }
	LaunchedEffect(landedWhenConnected) {
		if (landedWhenConnected) {
			delay(LANDED_CAPTION_MS)
			landedExpired = true
		}
	}
	val routeRes = connecting?.routeRes ?: R.string.connection_route_landed.takeIf { landedWhenConnected && !landedExpired }
	val routeLine = routeRes?.let { stringResource(it) }
	val caption = offlineCaption ?: routeLine ?: connectionTime
	val bodyStyle = MaterialTheme.typography.bodyMedium
	val captionSlotHeight = with(LocalDensity.current) { MaterialTheme.typography.labelSmall.lineHeight.toDp() }
	val captionAlpha by animateFloatAsState(
		targetValue = if (caption != null) 1f else 0f,
		animationSpec = tween(250, easing = FastOutSlowInEasing),
		label = "captionAlpha",
	)

	Column(horizontalAlignment = Alignment.CenterHorizontally) {
		Spacer(Modifier.height(14.dp))
		Text(
			text = label,
			style = if (connectionState is ConnectionState.Connecting) {
				MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Normal)
			} else {
				MaterialTheme.typography.labelSmall
			},
			color = when {
				connectionState.isFailure -> LocalNymColors.current.markerError
				connectionState == ConnectionState.Connected -> MaterialTheme.colorScheme.primary
				else -> MaterialTheme.colorScheme.onSurfaceVariant
			},
		)
		Spacer(Modifier.height(8.dp))
		// the slot keeps the one line height, the route glyph and second line hang below it so the rings stay put
		Box(Modifier.height(captionSlotHeight).wrapContentHeight(Alignment.Top, unbounded = true).graphicsLayer { alpha = captionAlpha }) {
			Column(horizontalAlignment = Alignment.CenterHorizontally) {
				if (routeLine != null) {
					RouteGlyph(landed = connecting?.landed ?: true, animationsOff = animationsOff)
					Spacer(Modifier.height(ROUTE_CAPTION_SPACING.dp))
				}
				// the glyph stays outside the fade, only the text cross-fades; the time is not keyed so it does not fade every second
				Crossfade(
					targetState = (offlineCaption ?: routeLine) to (routeLine != null && offlineCaption == null),
					modifier = Modifier.fillMaxWidth(),
					animationSpec = if (animationsOff) snap() else tween(CAPTION_FADE_MS),
					label = "captionText",
				) { (text, isRoute) ->
					Text(
						text = text ?: connectionTime ?: "",
						style = if (isRoute) bodyStyle else MaterialTheme.typography.labelSmall,
						textAlign = TextAlign.Center,
						modifier = Modifier.fillMaxWidth(),
						maxLines = 2,
						overflow = TextOverflow.Ellipsis,
						color = if (text != null) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.primary,
					)
				}
			}
		}
	}
}

@Composable
private fun RouteGlyph(landed: Boolean, animationsOff: Boolean) {
	val amber = LocalNymColors.current.markerConnecting
	val green = MaterialTheme.colorScheme.primary
	val phase = if (landed || animationsOff) {
		0f
	} else {
		rememberInfiniteTransition(label = "routeGlyph").animateFloat(
			initialValue = 0f,
			targetValue = 1f,
			animationSpec = infiniteRepeatable(tween(GLYPH_CYCLE_MS, easing = LinearEasing)),
			label = "routeGlyphPhase",
		).value
	}
	val bounce = remember { Animatable(1f) }
	LaunchedEffect(landed) {
		if (landed && !animationsOff) {
			bounce.snapTo(LANDED_BOUNCE_FROM)
			bounce.animateTo(1f, spring(dampingRatio = Spring.DampingRatioMediumBouncy))
		}
	}
	Canvas(Modifier.size(GLYPH_SIZE.dp).graphicsLayer(scaleX = bounce.value, scaleY = bounce.value)) {
		val u = size.width / GLYPH_SIZE
		if (landed) {
			drawLandedCheck(green, u)
		} else {
			drawRouteNodes(amber, phase, animationsOff, u)
		}
	}
}

// nodes light one after another like the iOS iterative variable colour, the dotted line flows with the cycle
private fun DrawScope.drawRouteNodes(color: Color, phase: Float, still: Boolean, u: Float) {
	val nodes = listOf(Offset(5f * u, 8f * u), Offset(23f * u, 8f * u), Offset(14f * u, 22f * u))
	val radius = NODE_RADIUS * u
	val stroke = Stroke(width = GLYPH_STROKE * u, cap = StrokeCap.Round)
	val lit = nodes.indices.map { i ->
		if (still) {
			1f
		} else {
			val d = ((phase - i / 3f) % 1f + 1f) % 1f
			DIM_ALPHA + (1f - DIM_ALPHA) * (1f - minOf(d * 3f, 1f))
		}
	}
	listOf(Triple(0, 1, true), Triple(0, 2, false), Triple(1, 2, false)).forEach { (from, to, dotted) ->
		val dir = nodes[to] - nodes[from]
		val unit = dir / dir.getDistance()
		val start = nodes[from] + unit * (radius + stroke.width)
		val end = nodes[to] - unit * (radius + stroke.width)
		val dash = if (dotted) PathEffect.dashPathEffect(floatArrayOf(1.5f * u, 3f * u), -phase * 4.5f * u) else null
		drawLine(color.copy(alpha = maxOf(lit[from], lit[to])), start, end, stroke.width, StrokeCap.Round, dash)
	}
	nodes.forEachIndexed { i, center -> drawCircle(color.copy(alpha = lit[i]), radius, center, style = stroke) }
}

private fun DrawScope.drawLandedCheck(color: Color, u: Float) {
	val stroke = Stroke(width = GLYPH_STROKE * u, cap = StrokeCap.Round, join = StrokeJoin.Round)
	drawCircle(color, 11f * u, center, style = stroke)
	val check = Path().apply {
		moveTo(9f * u, 14.5f * u)
		lineTo(12.5f * u, 18f * u)
		lineTo(19f * u, 10.5f * u)
	}
	drawPath(check, color, style = stroke)
}

private const val GLYPH_SIZE = 28
private const val CAPTION_FADE_MS = 250
private const val ROUTE_CAPTION_SPACING = 6
private const val GLYPH_CYCLE_MS = 1500
private const val NODE_RADIUS = 3f
private const val GLYPH_STROKE = 1.6f
private const val DIM_ALPHA = 0.35f
private const val LANDED_BOUNCE_FROM = 0.8f
private const val LANDED_CAPTION_MS = 3000L

/** Counts lifecycle resumes, to key values read from system settings. */
@Composable
private fun rememberResumeCount(): Int {
	var resumes by remember { mutableIntStateOf(0) }
	LifecycleResumeEffect(Unit) {
		resumes++
		onPauseOrDispose { }
	}
	return resumes
}

private fun areAnimationsOff(context: Context): Boolean = Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f

@Composable
@Preview(showBackground = true)
private fun ConnectionStatusNotProtectedPreview() {
	NymVPNTheme(Theme.DARK_MODE) {
		Surface(modifier = Modifier.background(MaterialTheme.colorScheme.background)) {
			ConnectionStatus(connectionState = ConnectionState.Disconnected, lockdown = false, vpnMode = Tunnel.Mode.TWO_HOP_MIXNET)
		}
	}
}

@Composable
@Preview(showBackground = true)
private fun ConnectionStatusConnectedPreview() {
	NymVPNTheme(Theme.LIGHT_MODE) {
		Surface(modifier = Modifier.background(MaterialTheme.colorScheme.background)) {
			ConnectionStatus(connectionState = ConnectionState.Connected, lockdown = false, vpnMode = Tunnel.Mode.TWO_HOP_MIXNET, connectionTime = "00:12:34")
		}
	}
}

@Composable
@Preview(showBackground = true)
private fun ConnectionStatusErrorPreview() {
	NymVPNTheme(Theme.DARK_MODE) {
		ConnectionStatus(connectionState = ConnectionState.Error(ErrorStateReason.InactiveSubscription), lockdown = false, vpnMode = Tunnel.Mode.TWO_HOP_MIXNET)
	}
}

@Composable
@Preview(showBackground = true)
private fun ConnectionStatusConnectingPreview() {
	NymVPNTheme(Theme.DARK_MODE) {
		ConnectionStatus(
			connectionState = ConnectionState.Connecting(StringValue.DynamicString("Choosing best servers"), step = 4),
			lockdown = false,
			vpnMode = Tunnel.Mode.FIVE_HOP_MIXNET,
		)
	}
}

@Composable
@Preview(showBackground = true)
private fun ConnectionStatusBlockedPreview() {
	NymVPNTheme(Theme.LIGHT_MODE) {
		ConnectionStatus(connectionState = ConnectionState.WaitingForConnection, lockdown = true, vpnMode = Tunnel.Mode.FIVE_HOP_MIXNET)
	}
}
