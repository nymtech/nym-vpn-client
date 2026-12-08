package net.nymtech.nymvpn.ui.screens.main.components

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableLongState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import kotlin.math.PI
import kotlin.math.cos
import kotlinx.coroutines.delay
import net.nymtech.vpn.backend.Tunnel

// dVPN: entry and exit rings, linked both ways. Mixnet: three mix layers as a 3x3 field with the five hops of a route lit.

private const val BOX = 80f
private const val LINE_WIDTH = 2f
private const val NODE_R = 3.5f
private const val NODE_STROKE = 1.5f
private const val HOP_SQUARE = 10f

// dVPN (converted from a 100-unit design box by 0.8): two open node rings joined by a lens of
// two hairline arcs; one packet goes out along the top, one comes back along the bottom, then the face rests.
private val DVPN_ENTRY = Offset(17.6f, 40f)
private val DVPN_EXIT = Offset(62.4f, 40f)
private const val DVPN_RING_R = 7.2f
private const val DVPN_RING_STROKE = 1.6f
private const val DVPN_CORE_R = 2f
private const val DVPN_ARC_STROKE = 1.12f
private const val DVPN_PACKET_R = 1.92f
private val DVPN_UP_P0 = Offset(24.4f, 37.52f)
private val DVPN_UP_C = Offset(40f, 30.4f)
private val DVPN_UP_P2 = Offset(55.6f, 37.52f)
private val DVPN_DOWN_P0 = Offset(55.6f, 42.48f)
private val DVPN_DOWN_C = Offset(40f, 49.6f)
private val DVPN_DOWN_P2 = Offset(24.4f, 42.48f)
private val DVPN_ARCS: Path = Path().apply {
	moveTo(DVPN_UP_P0.x, DVPN_UP_P0.y)
	quadraticTo(DVPN_UP_C.x, DVPN_UP_C.y, DVPN_UP_P2.x, DVPN_UP_P2.y)
	moveTo(DVPN_DOWN_P0.x, DVPN_DOWN_P0.y)
	quadraticTo(DVPN_DOWN_C.x, DVPN_DOWN_C.y, DVPN_DOWN_P2.x, DVPN_DOWN_P2.y)
}
private const val DVPN_RING_ALPHA = 0.9f
private const val DVPN_CORE_ALPHA = 0.55f
private const val DVPN_ARC_ALPHA = 0.28f
private const val DVPN_PACKET_ALPHA = 0.9f

// one 3 s cycle: out packet 0-1200, back packet 600-1800, core flashes on arrival, rest 2100-3000 (no frames)
private const val DVPN_CYCLE_MS = 3000L
private const val DVPN_TRIP_MS = 1200L
private const val DVPN_BACK_START_MS = 600L
private const val DVPN_FLASH_MS = 300L
private const val DVPN_REST_START_MS = 2100L

// reduced motion: both packets at u = 0.6, offset across the centre so the still frame reads as a round trip
private const val DVPN_STILL_U = 0.6f
private const val DVPN_STILL = -1L

// motion means something just happened: play a few cycles, then rest on the still frame
private const val DVPN_CYCLES_BEFORE_SETTLE = 3

private val MIX_ENTRY = Offset(8f, 40f)
private val MIX_EXIT = Offset(72f, 40f)
private val LAYER_X = floatArrayOf(24f, 40f, 56f)
private val LAYER_Y = floatArrayOf(22f, 40f, 58f)
private val MIX_ROUTES: List<List<Offset>> = listOf(
	listOf(MIX_ENTRY, Offset(24f, 22f), Offset(40f, 58f), Offset(56f, 22f), MIX_EXIT),
	listOf(MIX_ENTRY, Offset(24f, 40f), Offset(40f, 22f), Offset(56f, 40f), MIX_EXIT),
	listOf(MIX_ENTRY, Offset(24f, 58f), Offset(40f, 22f), Offset(56f, 58f), MIX_EXIT),
	listOf(MIX_ENTRY, Offset(24f, 40f), Offset(40f, 58f), Offset(56f, 40f), MIX_EXIT),
)

// built once in box units, scaled at draw time
private val MIX_ROUTE_PATHS: List<Path> = MIX_ROUTES.map { route ->
	Path().apply {
		route.forEachIndexed { i, point -> if (i == 0) moveTo(point.x, point.y) else lineTo(point.x, point.y) }
	}
}

private const val MIX_TICK_MS = 120L
private const val MIX_TICKS_PER_HOP = 2

// five hops and one rest beat
private const val MIX_PASS = 6
private const val MIX_PASSES_PER_ROUTE = 2
private const val DIM = 0.32f
private const val TRAIL = 0.6f
private const val ROUTE_ALPHA = 0.4f

/** Decorative, no content description. [lit] is true only while connected; [playing] steps a packet through the hops. */
@Composable
fun MarkerFace(vpnMode: Tunnel.Mode, lit: Boolean, playing: Boolean, litColor: Color, unlitColor: Color, modifier: Modifier = Modifier, replayKey: Int = 0) {
	val play = lit && playing
	val color = if (lit) litColor else unlitColor
	if (vpnMode.isTwoHop()) {
		val cycle = rememberDvpnCycle(play, replayKey)
		Canvas(modifier = modifier) {
			// read in the draw phase only: the face redraws per frame without recomposing
			drawDvpnFace(color, lit, cycle.longValue, size.minDimension / BOX)
		}
		return
	}
	val tick = rememberTick(play, MIX_TICK_MS)
	Canvas(modifier = modifier) {
		drawMixnetFace(color, lit, play, tick, size.minDimension / BOX)
	}
}

// cycle time in ms, or DVPN_STILL when not playing or settled; requests no frames during the rest, once settled or in the background.
// Plays DVPN_CYCLES_BEFORE_SETTLE cycles, then rests on the still round-trip frame; [replayKey] (a resume) or a state change plays it again.
@Composable
private fun rememberDvpnCycle(running: Boolean, replayKey: Int): MutableLongState {
	val cycle = remember { mutableLongStateOf(DVPN_STILL) }
	LaunchedEffect(running, replayKey) {
		cycle.longValue = if (running) 0L else DVPN_STILL
		if (!running) return@LaunchedEffect
		repeat(DVPN_CYCLES_BEFORE_SETTLE) { pass ->
			val start = withFrameMillis { it }
			cycle.longValue = 0L
			while (true) {
				val t = withFrameMillis { it } - start
				if (t >= DVPN_REST_START_MS) break
				cycle.longValue = t
			}
			cycle.longValue = DVPN_REST_START_MS
			if (pass < DVPN_CYCLES_BEFORE_SETTLE - 1) delay(DVPN_CYCLE_MS - DVPN_REST_START_MS)
		}
		cycle.longValue = DVPN_STILL
	}
	return cycle
}

// waits for a drawn frame on every tick, so it pauses in the background
@Composable
private fun rememberTick(running: Boolean, tickMs: Long): Int {
	var tick by remember { mutableIntStateOf(0) }
	LaunchedEffect(running, tickMs) {
		tick = 0
		while (running) {
			delay(tickMs)
			withFrameNanos { }
			tick++
		}
	}
	return tick
}

private fun DrawScope.drawDvpnFace(color: Color, lit: Boolean, t: Long, scale: Float) {
	val ringStroke = Stroke(width = DVPN_RING_STROKE * scale)
	if (!lit) {
		// not protected: two hops, not yet linked
		drawCircle(color = color, radius = DVPN_RING_R * scale, center = DVPN_ENTRY * scale, style = ringStroke)
		drawCircle(color = color, radius = DVPN_RING_R * scale, center = DVPN_EXIT * scale, style = ringStroke)
		return
	}
	val still = t == DVPN_STILL
	drawCircle(color = color, radius = DVPN_RING_R * scale, center = DVPN_ENTRY * scale, style = ringStroke, alpha = DVPN_RING_ALPHA)
	drawCircle(color = color, radius = DVPN_RING_R * scale, center = DVPN_EXIT * scale, style = ringStroke, alpha = DVPN_RING_ALPHA)
	this.scale(scale = scale, pivot = Offset.Zero) {
		drawPath(path = DVPN_ARCS, color = color, alpha = DVPN_ARC_ALPHA, style = Stroke(width = DVPN_ARC_STROKE, cap = StrokeCap.Round))
	}
	val entryCore = if (still) 1f else flash(t, DVPN_BACK_START_MS + DVPN_TRIP_MS)
	val exitCore = if (still) 1f else flash(t, DVPN_TRIP_MS)
	drawCircle(color = color, radius = DVPN_CORE_R * scale, center = DVPN_ENTRY * scale, alpha = entryCore)
	drawCircle(color = color, radius = DVPN_CORE_R * scale, center = DVPN_EXIT * scale, alpha = exitCore)
	if (still) {
		drawPacket(color, bezier(DVPN_UP_P0, DVPN_UP_C, DVPN_UP_P2, DVPN_STILL_U), 1f, scale)
		drawPacket(color, bezier(DVPN_DOWN_P0, DVPN_DOWN_C, DVPN_DOWN_P2, DVPN_STILL_U), 1f, scale)
		return
	}
	tripProgress(t, 0L)?.let { x -> drawPacket(color, bezier(DVPN_UP_P0, DVPN_UP_C, DVPN_UP_P2, ease(x)), envelope(x), scale) }
	tripProgress(t, DVPN_BACK_START_MS)?.let { x -> drawPacket(color, bezier(DVPN_DOWN_P0, DVPN_DOWN_C, DVPN_DOWN_P2, ease(x)), envelope(x), scale) }
}

private fun DrawScope.drawPacket(color: Color, center: Offset, envelope: Float, scale: Float) {
	drawCircle(color = color, radius = DVPN_PACKET_R * scale, center = center * scale, alpha = DVPN_PACKET_ALPHA * envelope)
}

// 0..1 while a packet that starts at [startMs] is travelling, else null
private fun tripProgress(t: Long, startMs: Long): Float? {
	val elapsed = t - startMs
	return if (elapsed in 0 until DVPN_TRIP_MS) elapsed.toFloat() / DVPN_TRIP_MS else null
}

// a core brightens to full on arrival and settles back over DVPN_FLASH_MS
private fun flash(t: Long, arrivalMs: Long): Float {
	val elapsed = t - arrivalMs
	if (elapsed !in 0 until DVPN_FLASH_MS) return DVPN_CORE_ALPHA
	return DVPN_CORE_ALPHA + (1f - DVPN_CORE_ALPHA) * (1f - elapsed.toFloat() / DVPN_FLASH_MS)
}

// sine in-out: leaves gently, arrives gently
private fun ease(x: Float): Float = 0.5f - 0.5f * cos(PI.toFloat() * x)

// fades in out of a node, dissolves into the next
private fun envelope(x: Float): Float = minOf(1f, x / 0.15f, (1f - x) / 0.15f)

private fun bezier(p0: Offset, c: Offset, p2: Offset, u: Float): Offset {
	val v = 1f - u
	return Offset(v * v * p0.x + 2f * v * u * c.x + u * u * p2.x, v * v * p0.y + 2f * v * u * c.y + u * u * p2.y)
}

private fun DrawScope.drawMixnetFace(color: Color, lit: Boolean, playing: Boolean, tick: Int, scale: Float) {
	val step = tick / MIX_TICKS_PER_HOP
	val routeIndex = if (playing) (step / (MIX_PASS * MIX_PASSES_PER_ROUTE)) % MIX_ROUTES.size else 0
	val route = MIX_ROUTES[routeIndex]
	// lit hop, -1 still
	val hop = if (playing) step % MIX_PASS else -1

	if (lit) {
		this.scale(scale = scale, pivot = Offset.Zero) {
			drawPath(path = MIX_ROUTE_PATHS[routeIndex], color = color, alpha = if (playing) ROUTE_ALPHA else 1f, style = Stroke(width = LINE_WIDTH))
		}
	} else {
		drawNode(color, MIX_ENTRY, scale)
		drawNode(color, MIX_EXIT, scale)
	}
	for (x in LAYER_X) {
		for (y in LAYER_Y) {
			val onRoute = lit && route.any { it.x == x && it.y == y }
			if (!onRoute) drawNode(color, Offset(x, y), scale)
		}
	}
	if (lit) {
		route.forEachIndexed { i, point ->
			val alpha = when {
				hop < 0 || i == hop -> 1f
				i < hop -> TRAIL
				else -> DIM
			}
			drawSquare(color, Offset(point.x - HOP_SQUARE / 2f, point.y - HOP_SQUARE / 2f), HOP_SQUARE, true, alpha, scale)
		}
	}
}

private fun DrawScope.drawNode(color: Color, center: Offset, scale: Float) {
	drawCircle(color = color, radius = NODE_R * scale, center = center * scale, style = Stroke(width = NODE_STROKE * scale))
}

// filled squares fold the outline in, so one alpha covers both
private fun DrawScope.drawSquare(color: Color, topLeft: Offset, side: Float, filled: Boolean, alpha: Float, scale: Float) {
	if (filled) {
		val half = LINE_WIDTH / 2f
		drawRect(color = color, topLeft = Offset(topLeft.x - half, topLeft.y - half) * scale, size = Size(side + LINE_WIDTH, side + LINE_WIDTH) * scale, alpha = alpha)
	} else {
		drawRect(color = color, topLeft = topLeft * scale, size = Size(side, side) * scale, alpha = alpha, style = Stroke(width = LINE_WIDTH * scale))
	}
}
