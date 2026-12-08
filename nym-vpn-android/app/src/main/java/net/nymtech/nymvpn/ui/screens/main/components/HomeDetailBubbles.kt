package net.nymtech.nymvpn.ui.screens.main.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideIn
import androidx.compose.animation.slideOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

// the seats in route order: your side first, then the exit
private enum class Seat(val alignment: Alignment, val towardCentreX: Int, val towardCentreY: Int, val endAligned: Boolean) {
	TOP_START(Alignment.TopStart, 1, 1, false),
	BOTTOM_START(Alignment.BottomStart, 1, -1, false),
	TOP_END(Alignment.TopEnd, -1, 1, true),
	BOTTOM_END(Alignment.BottomEnd, -1, -1, true),
}

private val EmphasizedDecelerate = CubicBezierEasing(0.05f, 0.7f, 0.1f, 1f)
private val EmphasizedAccelerate = CubicBezierEasing(0.3f, 0f, 0.8f, 0.15f)
private const val ENTER_MS = 200
private const val ENTER_STAGGER_MS = 80
private const val EXIT_MS = 150
private const val EXIT_STAGGER_MS = 40

// 6dp toward the marker centre, along the diagonal
private const val TRAVEL_DP = 4.2f
private const val IP_MAX_CHARS = 17
private const val IP_KEEP = 8

/**
 * Nerd mode: small read-only facts in the corners around the connection marker.
 * Each fact has one fixed seat: the start column is your side, the end column is the exit; the top row says what,
 * the bottom row says how it is going. A missing fact leaves its seat empty and nothing moves to fill it.
 * Values come from data the app already holds: showing a bubble starts no request.
 */
@Composable
fun HomeDetailBubbles(visible: Boolean, topStart: HomeBubble?, bottomStart: HomeBubble?, topEnd: HomeBubble?, bottomEnd: HomeBubble?, modifier: Modifier = Modifier) {
	val context = LocalContext.current
	val animationsOff = remember(context) { areAnimationsOff(context) }
	val bubbles = listOf(Seat.TOP_START to topStart, Seat.BOTTOM_START to bottomStart, Seat.TOP_END to topEnd, Seat.BOTTOM_END to bottomEnd)
	val present = bubbles.filter { it.second != null }.map { it.first }
	Box(modifier = modifier.fillMaxSize().padding(horizontal = 12.dp, vertical = 4.dp)) {
		bubbles.forEach { (seat, bubble) ->
			val order = present.indexOf(seat).coerceAtLeast(0)
			Corner(visible, bubble, seat, order, present.size, animationsOff)
		}
	}
}

@Composable
private fun BoxScope.Corner(visible: Boolean, bubble: HomeBubble?, seat: Seat, order: Int, count: Int, animationsOff: Boolean) {
	val travel = with(LocalDensity.current) { TRAVEL_DP.dp.toPx() }
	val rtl = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1 else 1
	val toward = IntOffset((seat.towardCentreX * rtl * travel).roundToInt(), (seat.towardCentreY * travel).roundToInt())
	val enter = if (animationsOff) {
		EnterTransition.None
	} else {
		val spec = { tween<Float>(ENTER_MS, order * ENTER_STAGGER_MS, EmphasizedDecelerate) }
		fadeIn(spec()) + slideIn(tween(ENTER_MS, order * ENTER_STAGGER_MS, EmphasizedDecelerate)) { toward }
	}
	val exitDelay = (count - 1 - order).coerceAtLeast(0) * EXIT_STAGGER_MS
	val exit = if (animationsOff) {
		ExitTransition.None
	} else {
		fadeOut(tween(EXIT_MS, exitDelay, EmphasizedAccelerate)) + slideOut(tween(EXIT_MS, exitDelay, EmphasizedAccelerate)) { toward }
	}
	AnimatedVisibility(visible = visible && bubble != null, enter = enter, exit = exit, modifier = Modifier.align(seat.alignment)) {
		bubble?.let { DetailBubble(it, seat.endAligned) }
	}
}

@Composable
private fun DetailBubble(bubble: HomeBubble, endAligned: Boolean) {
	val colors = MaterialTheme.colorScheme
	Column(
		horizontalAlignment = if (endAligned) Alignment.End else Alignment.Start,
		verticalArrangement = Arrangement.spacedBy(2.dp),
		modifier = Modifier
			.widthIn(min = 72.dp, max = 136.dp)
			.background(colors.surfaceContainer, RoundedCornerShape(14.dp))
			.padding(horizontal = 10.dp, vertical = 6.dp)
			.clearAndSetSemantics { contentDescription = bubble.description },
	) {
		Row(verticalAlignment = Alignment.CenterVertically) {
			bubble.dotColor?.let {
				Box(Modifier.size(6.dp).background(it, CircleShape))
				Spacer(Modifier.width(6.dp))
			}
			Text(
				bubble.label,
				style = TextStyle(fontSize = 11.sp, lineHeight = 14.sp, fontWeight = FontWeight.Medium, letterSpacing = 0.4.sp),
				color = colors.onSurfaceVariant,
			)
		}
		Row(verticalAlignment = Alignment.CenterVertically) {
			Text(
				middleEllipsis(bubble.value),
				style = TextStyle(fontSize = 13.sp, lineHeight = 16.sp, fontFamily = FontFamily.Monospace, fontFeatureSettings = "tnum"),
				color = colors.onSurface,
				maxLines = 1,
			)
			bubble.level?.let { LoadDots(it, colors.onSurface, colors.onSurfaceVariant.copy(alpha = 0.4f)) }
		}
	}
}

@Composable
private fun LoadDots(level: Int, filled: Color, empty: Color) {
	Spacer(Modifier.width(6.dp))
	Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
		repeat(3) { i -> Box(Modifier.size(4.dp).background(if (i < level) filled else empty, CircleShape)) }
	}
}

// long addresses keep their ends; the a11y label carries the full value
private fun middleEllipsis(value: String): String = if (value.length <= IP_MAX_CHARS) value else value.take(IP_KEEP) + "…" + value.takeLast(IP_KEEP)
