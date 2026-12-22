package com.playroadwright.junctions

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotateRad
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.playroadwright.game.junctions.approaches
import com.playroadwright.game.junctions.bearing
import com.playroadwright.game.junctions.entries
import com.playroadwright.game.junctions.exits
import com.playroadwright.game.junctions.label
import com.playroadwright.game.junctions.serves
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.drawGlyph
import com.playroadwright.sun
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import uniffi.roadwright_native.JunctionLane
import uniffi.roadwright_native.JunctionView
import uniffi.roadwright_native.SignalPhase

// The junction as a small plan. Spread the roads out around the centre so
// a short or curved street still has room for a finger. Keep the angles
// and lane order from the map. With `showsSigns` it marks each road that
// comes in, with its sign. Otherwise it marks each lane that comes in,
// with where it may go, or what the phase lets through. Tap a mark to
// choose it. With no `choose` it only shows. Ported from the iOS
// JunctionDiagram.
@Composable
internal fun JunctionDiagram(
    junction: JunctionView,
    selected: JunctionLane?,
    phase: SignalPhase?,
    showsSigns: Boolean,
    modifier: Modifier = Modifier,
    // A tap on a way out joins the chosen lane to it, or cuts it off. The
    // ways that are cut show as dashes.
    link: ((JunctionLane) -> Unit)? = null,
    choose: ((JunctionLane) -> Unit)? = null,
) {
    // Kept as a picture of its own: the town goes on behind the panel, and
    // would have every curve drawn again at each frame of its traffic.
    val still = Modifier.graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
    BoxWithConstraints(modifier.then(still).clip(RoundedCornerShape(18.dp)).background(GRASS)) {
        val center = Offset(maxWidth.value / 2, maxHeight.value / 2)
        val width = minOf(17f, 74f / (junction.lanes.maxOfOrNull { it.count.toInt() } ?: 1) / 2)
        val radius = minOf(center.x, center.y) - 25
        val entries = remember(junction) { junction.entries }
        val arms = if (showsSigns) remember(junction) { junction.approaches } else entries
        // Roads with lanes both ways, whose lanes sit each side of the middle.
        val paired = remember(junction) {
            junction.lanes.groupBy { it.road }.filterValues { lanes -> lanes.any { it.incoming } && lanes.any { !it.incoming } }.keys
        }
        // In points from the top left.
        fun position(lane: JunctionLane, distance: Float): Offset {
            val outward = lane.bearing.toFloat()
            var across = lane.count.toFloat() - lane.index.toFloat() - 0.5f
            if (lane.road !in paired) across -= lane.count.toFloat() / 2
            val offset = across * width * (if (lane.incoming) -1 else 1)
            return Offset(
                center.x + sin(outward) * distance + cos(outward) * offset,
                center.y - cos(outward) * distance + sin(outward) * offset)
        }
        fun active(lane: JunctionLane) = if (showsSigns) selected?.road == lane.road else selected?.id == lane.id

        Canvas(Modifier.matchParentSize()) {
            scale(density, Offset.Zero) {
                for (outline in listOf(true, false)) {
                    for (lane in junction.lanes) {
                        val chosen = showsSigns && lane.incoming && active(lane)
                        drawLine(
                            if (outline) ink else if (chosen) sun else paper,
                            position(lane, 0f), position(lane, radius * 4),
                            width + if (outline) 4 else 1, StrokeCap.Round)
                    }
                }
                for (lane in junction.lanes) {
                    if (lane.incoming) continue
                    val end = position(lane, radius)
                    rotateRad(lane.bearing.toFloat(), end) { drawGlyph(Glyph.UP, ink, end - Offset(6f, 6f), 12f) }
                }
                if (!showsSigns) links(entries, junction.exits, selected, phase, radius, link != null, ::position)
                for (lane in arms) {
                    val at = position(lane, radius)
                    val size = if (showsSigns) 30f else width + 1
                    val fill = when {
                        phase != null -> if (phase.serves(lane.id)) junctionGreen else junctionRed
                        active(lane) -> sun
                        else -> paper
                    }
                    drawCircle(fill, size / 2, at)
                    drawCircle(ink, size / 2, at, style = Stroke(1.6f))
                    if (showsSigns && lane.sign != 0u) {
                        translate(at.x - 9.5f, at.y - 9.5f) { drawSign(lane.sign, 19f) }
                    } else {
                        val box = minOf(size - 2, 14f)
                        rotateRad(lane.bearing.toFloat(), at) { drawGlyph(Glyph.DOWN, ink, at - Offset(box / 2, box / 2), box) }
                    }
                }
            }
        }
        if (choose == null) {
            Box(Modifier.matchParentSize().clearAndSetSemantics {})
        } else {
            // On a wide road the marks sit closer than a finger. Pick the
            // closest within reach, as iOS does there. The junction is read
            // again as the town goes on, which must not cut a tap short.
            val tapped by rememberUpdatedState { point: Offset ->
                fun distance(lane: JunctionLane) = (position(lane, radius) - point).getDistance()
                val lane = (if (link == null) arms else arms + junction.exits).minByOrNull(::distance)
                when {
                    lane == null || distance(lane) > 24 -> Unit
                    lane.incoming -> choose(lane)
                    else -> link?.invoke(lane)
                }
            }
            Box(
                Modifier.matchParentSize().pointerInput(Unit) {
                    detectTapGestures { tapped(Offset(it.x / density, it.y / density)) }
                },
            )
            // Each mark is a button for TalkBack. The list under the plan
            // has the ways out.
            for (lane in arms) {
                val at = position(lane, radius)
                Box(
                    Modifier.offset((at.x - 22).dp, (at.y - 22).dp).size(44.dp).semantics {
                        contentDescription = "From ${lane.label}"
                        role = Role.Button
                        onClick { choose(lane); true }
                    },
                )
            }
        }
    }
}

// Where each lane that comes in may go: blue for the chosen lane, or for
// the phase, green where it lets traffic through and faint red where it
// does not. A dashed green turn gives way.
private fun DrawScope.links(
    entries: List<JunctionLane>,
    exits: List<JunctionLane>,
    selected: JunctionLane?,
    phase: SignalPhase?,
    radius: Float,
    showsCut: Boolean,
    position: (JunctionLane, Float) -> Offset,
) {
    val movements = phase?.movements?.associateBy { it.entry to it.exit }
    val link = Path()
    for (entry in entries) {
        if (phase == null && entry.id != selected?.id) continue
        for (exit in exits) {
            val cut = exit.id !in entry.exits
            if (cut && !showsCut) continue
            val movement = movements?.get(entry.id to exit.id)
            val active = phase == null || movement != null
            val colour = when {
                cut -> ink.copy(alpha = 0.55f)
                phase == null -> BLUE
                active -> junctionGreen
                else -> junctionRed.copy(alpha = 0.26f)
            }
            val start = position(entry, radius - 7)
            val one = position(entry, 5f)
            val two = position(exit, 5f)
            val end = position(exit, radius - 12)
            link.reset()
            link.moveTo(start.x, start.y)
            link.cubicTo(one.x, one.y, two.x, two.y, end.x, end.y)
            val style = when {
                cut -> CUT_LINK
                !active -> THIN_LINK
                movement?.protected == false -> GIVE_WAY_LINK
                else -> LINK
            }
            drawPath(link, colour, style = style)
        }
    }
}

// A road sign in a square of `side`: none, give way or stop.
internal fun DrawScope.drawSign(kind: UInt, side: Float) {
    if (kind == 0u) {
        drawGlyph(JunctionGlyphs.NO_SIGN, ink, box = side)
        return
    }
    val yield = kind == 1u
    val shape = if (yield) TRIANGLE else OCTAGON
    val r = side / 2
    translate(r, if (yield) r * 0.8f else r) {
        scale(r, Offset.Zero) {
            drawPath(shape, SIGN_RED)
            scale(0.67f, Offset.Zero) {
                drawPath(shape, Color.White, style = if (yield) Fill else Stroke(1.4f / (r * 0.67f)))
            }
        }
    }
}

// A polygon of radius 1 around the origin, for the signs.
private fun polygon(sides: Int, turn: Double) = Path().apply {
    for (i in 0 until sides) {
        val a = turn + i * 2 * PI / sides
        if (i == 0) moveTo(cos(a).toFloat(), sin(a).toFloat()) else lineTo(cos(a).toFloat(), sin(a).toFloat())
    }
    close()
}

// A sign as a picture of its own, for the buttons that choose one.
@Composable
internal fun SignIcon(kind: UInt, modifier: Modifier = Modifier) {
    Canvas(modifier) { drawSign(kind, size.minDimension) }
}

private val GRASS = Color(0xFFBDDE8F)
// The system colours that iOS draws the diagram with.
internal val junctionGreen = Color(0xFF34C759)
internal val junctionRed = Color(0xFFFF3B30)
private val BLUE = Color(0xFF007AFF)
private val SIGN_RED = Color(0xFFE32E29)
private val TRIANGLE = polygon(3, PI / 2)
private val OCTAGON = polygon(8, PI / 8)
private val LINK = Stroke(4f, cap = StrokeCap.Round)
private val THIN_LINK = Stroke(2f, cap = StrokeCap.Round)
private val CUT_LINK = Stroke(2f, cap = StrokeCap.Round, pathEffect = PathEffect.dashPathEffect(floatArrayOf(3f, 6f)))
private val GIVE_WAY_LINK = Stroke(4f, cap = StrokeCap.Round, pathEffect = PathEffect.dashPathEffect(floatArrayOf(5f, 6f)))
