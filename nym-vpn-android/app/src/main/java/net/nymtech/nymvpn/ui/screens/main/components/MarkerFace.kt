package net.nymtech.nymvpn.ui.screens.main.components

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import net.nymtech.vpn.backend.Tunnel
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

// Marker v1.2c. All geometry is in an 86-unit box, scaled at draw time.

private const val FRAME_MS = 1000L / 30
private const val BOX = 86f
private const val MID_Y = 43f
private const val PACKET_R = 2.064f

// dVPN: a packet goes device, entry, exit, service and back, swelling each node it pauses in

private val DEVICE = Offset(3.225f, MID_Y)
private val ENTRY = Offset(22.575f, MID_Y)
private val EXIT = Offset(63.425f, MID_Y)
private val SERVICE = Offset(82.775f, MID_Y)

private const val END_RING_R = 2.365f
private const val END_RING_STROKE = 1.1825f
private const val END_RING_ALPHA = 0.7f
private const val GATEWAY_R = 6.45f
private const val LANE_STROKE = 1.204f
private const val LANE_ALPHA = 0.24f
private const val LANE_BOW = 8.2417f
private const val LANE_REACH = 13.6167f

private const val DVPN_HOP_MS = 300
private const val DVPN_TUNNEL_MS = 600
private const val DVPN_PAUSE_MS = 350
private const val SWELL = 0.3f

private val DVPN_LANES = Path().apply {
	moveTo(DEVICE.x + END_RING_R, MID_Y)
	lineTo(ENTRY.x, MID_Y)
	for (bow in floatArrayOf(-LANE_BOW, LANE_BOW)) {
		moveTo(ENTRY.x, MID_Y)
		cubicTo(ENTRY.x + LANE_REACH, MID_Y + bow, EXIT.x - LANE_REACH, MID_Y + bow, EXIT.x, MID_Y)
	}
	lineTo(SERVICE.x - END_RING_R, MID_Y)
}

// cubic lane from entry (t = 0) to exit (t = 1)
private fun lanePoint(bow: Float, t: Float): Offset {
	val u = 1f - t
	val x = u * u * u * ENTRY.x + 3 * u * u * t * (ENTRY.x + LANE_REACH) + 3 * u * t * t * (EXIT.x - LANE_REACH) + t * t * t * EXIT.x
	return Offset(x, MID_Y + 3 * u * t * bow)
}

private sealed class DvpnLeg(val ms: Int)

private class Pause(val node: Offset) : DvpnLeg(DVPN_PAUSE_MS)

private class Move(ms: Int, val at: (Float) -> Offset) : DvpnLeg(ms)

// out over the upper lane, back over the lower one
private val DVPN_LEGS = listOf(
	Pause(DEVICE),
	Move(DVPN_HOP_MS) { lerp(DEVICE, ENTRY, it) },
	Pause(ENTRY),
	Move(DVPN_TUNNEL_MS) { lanePoint(-LANE_BOW, it) },
	Pause(EXIT),
	Move(DVPN_HOP_MS) { lerp(EXIT, SERVICE, it) },
	Pause(SERVICE),
	Move(DVPN_HOP_MS) { lerp(SERVICE, EXIT, it) },
	Pause(EXIT),
	Move(DVPN_TUNNEL_MS) { lanePoint(LANE_BOW, 1f - it) },
	Pause(ENTRY),
	Move(DVPN_HOP_MS) { lerp(ENTRY, DEVICE, it) },
)
private val DVPN_LOOP_MS = DVPN_LEGS.sumOf { it.ms }

// Mixnet: two packets leave opposite ends, cross and come home; the route crossfades to the next while they are home

private val MIX_ENTRY = Offset(8.6f, MID_Y)
private val MIX_EXIT = Offset(77.4f, MID_Y)
private val LAYER_X = floatArrayOf(25.8f, 43f, 60.2f)
private val LAYER_Y = floatArrayOf(23.65f, 43f, 62.35f)
private const val SOLID_R = 4.945f
private const val HOLLOW_R = 3.7625f
private const val HOLLOW_STROKE = 1.6125f
private const val ROUTE_STROKE = 1.29f
private const val ROUTE_ALPHA = 0.3f

private const val MIX_CYCLE_MS = 3000L
private const val MIX_CROSSFADE_MS = 450L
private const val MIX_PERIOD_MS = MIX_CYCLE_MS + MIX_CROSSFADE_MS

// the trail is the packet's earlier positions, so it stretches with speed
private const val TRAIL_STEP_MS = 45L
private val TRAIL_ALPHA = floatArrayOf(1f, 0.45f, 0.25f, 0.12f)
private val TRAIL_SIZE = floatArrayOf(1f, 0.85f, 0.7f, 0.55f)

/** [rows] is the row taken in each mix layer. */
private class MixRoute(private val rows: IntArray) {
	private val points = listOf(MIX_ENTRY) + rows.mapIndexed { layer, row -> Offset(LAYER_X[layer], LAYER_Y[row]) } + MIX_EXIT
	private val segments = FloatArray(points.size - 1) { (points[it + 1] - points[it]).getDistance() }
	val length = segments.sum()
	val path = Path().apply {
		moveTo(points.first().x, points.first().y)
		points.drop(1).forEach { lineTo(it.x, it.y) }
	}

	fun uses(layer: Int, row: Int) = rows[layer] == row

	fun at(distance: Float): Offset {
		var left = distance.coerceIn(0f, length)
		segments.forEachIndexed { i, segment ->
			if (left <= segment) return lerp(points[i], points[i + 1], left / segment)
			left -= segment
		}
		return points.last()
	}
}

// the first route is the one shown at rest
private val MIX_ROUTES = listOf(
	MixRoute(intArrayOf(1, 0, 1)),
	MixRoute(intArrayOf(0, 2, 0)),
	MixRoute(intArrayOf(2, 1, 0)),
	MixRoute(intArrayOf(1, 2, 1)),
	MixRoute(intArrayOf(0, 1, 2)),
)

// 0 at home, 1 at the far end
private fun outAndBack(fraction: Float) = (1f - cos(2f * PI.toFloat() * fraction)) / 2f

/** Decorative, no content description. [lit] is true only while connected; [playing] runs the packet motion. */
@Composable
fun MarkerFace(vpnMode: Tunnel.Mode, lit: Boolean, playing: Boolean, litColor: Color, unlitColor: Color, modifier: Modifier = Modifier) {
	val play = lit && playing
	val clock = rememberPlayClock(play, vpnMode)
	val color = if (lit) litColor else unlitColor
	Canvas(modifier = modifier) {
		// read in the draw phase only, so motion redraws without recomposing
		val elapsed = if (play) clock.value else null
		scale(scale = size.minDimension / BOX, pivot = Offset.Zero) {
			if (vpnMode.isTwoHop()) drawDvpnFace(color, lit, elapsed) else drawMixnetFace(color, lit, elapsed)
		}
	}
}

// frame-driven, so it pauses in the background and requests no frames when stopped
@Composable
private fun rememberPlayClock(running: Boolean, vpnMode: Tunnel.Mode): State<Long> {
	val elapsed = remember { mutableLongStateOf(0L) }
	LaunchedEffect(running, vpnMode) {
		elapsed.longValue = 0L
		if (!running) return@LaunchedEffect
		val start = withFrameMillis { it }
		// 30 fps is enough for the marker; skip the frames in between
		while (true) {
			withFrameMillis {
				if (it - start - elapsed.longValue >= FRAME_MS) elapsed.longValue = it - start
			}
		}
	}
	return elapsed
}

// unlit marks keep full alpha so they still read in the faint track colour
private fun emphasis(lit: Boolean, alpha: Float) = if (lit) alpha else 1f

private fun DrawScope.drawDvpnFace(color: Color, lit: Boolean, elapsedMs: Long?) {
	var packet: Offset? = null
	var swellNode: Offset? = null
	var swell = 0f
	if (elapsedMs != null) {
		var t = (elapsedMs % DVPN_LOOP_MS).toInt()
		var leg = DVPN_LEGS.first()
		for (next in DVPN_LEGS) {
			leg = next
			if (t < leg.ms) break
			t -= leg.ms
		}
		val f = t.toFloat() / leg.ms
		when (leg) {
			is Pause -> {
				swellNode = leg.node
				swell = sin(PI.toFloat() * f)
			}
			is Move -> packet = leg.at(FastOutSlowInEasing.transform(f))
		}
	}
	fun grow(node: Offset) = if (node == swellNode) 1f + SWELL * swell else 1f

	drawPath(DVPN_LANES, color, alpha = emphasis(lit, LANE_ALPHA), style = Stroke(width = LANE_STROKE, cap = StrokeCap.Round))
	packet?.let { drawCircle(color, radius = PACKET_R, center = it) }
	for (node in arrayOf(DEVICE, SERVICE)) {
		drawCircle(color, radius = END_RING_R * grow(node), center = node, alpha = emphasis(lit, END_RING_ALPHA), style = Stroke(END_RING_STROKE))
	}
	for (node in arrayOf(ENTRY, EXIT)) {
		drawCircle(color, radius = GATEWAY_R * grow(node), center = node)
	}
}

// unlit shows no route; lit but still shows the first route
private fun DrawScope.drawMixnetFace(color: Color, lit: Boolean, elapsedMs: Long?) {
	val cycle = (elapsedMs ?: 0L) / MIX_PERIOD_MS
	val t = (elapsedMs ?: 0L) % MIX_PERIOD_MS
	val route = MIX_ROUTES[(cycle % MIX_ROUTES.size).toInt()]
	val next = MIX_ROUTES[((cycle + 1) % MIX_ROUTES.size).toInt()]
	val fade = if (t >= MIX_CYCLE_MS) (t - MIX_CYCLE_MS).toFloat() / MIX_CROSSFADE_MS else 0f

	if (lit) {
		val stroke = Stroke(width = ROUTE_STROKE)
		drawPath(route.path, color, alpha = ROUTE_ALPHA * (1f - fade), style = stroke)
		if (fade > 0f) drawPath(next.path, color, alpha = ROUTE_ALPHA * fade, style = stroke)
	}
	for (layer in LAYER_X.indices) {
		for (row in LAYER_Y.indices) {
			val center = Offset(LAYER_X[layer], LAYER_Y[row])
			val solid = if (!lit) 0f else (if (route.uses(layer, row)) 1f - fade else 0f) + (if (next.uses(layer, row)) fade else 0f)
			if (solid < 1f) drawCircle(color, radius = HOLLOW_R, center = center, alpha = 1f - solid, style = Stroke(HOLLOW_STROKE))
			if (solid > 0f) drawCircle(color, radius = SOLID_R, center = center, alpha = solid)
		}
	}
	drawCircle(color, radius = SOLID_R, center = MIX_ENTRY)
	drawCircle(color, radius = SOLID_R, center = MIX_EXIT)

	if (elapsedMs == null || t >= MIX_CYCLE_MS) return
	for (k in TRAIL_ALPHA.indices.reversed()) {
		val at = t - k * TRAIL_STEP_MS
		if (at < 0) continue
		val distance = outAndBack(at.toFloat() / MIX_CYCLE_MS) * route.length
		val radius = PACKET_R * TRAIL_SIZE[k]
		drawCircle(color, radius = radius, center = route.at(distance), alpha = TRAIL_ALPHA[k])
		drawCircle(color, radius = radius, center = route.at(route.length - distance), alpha = TRAIL_ALPHA[k])
	}
}
