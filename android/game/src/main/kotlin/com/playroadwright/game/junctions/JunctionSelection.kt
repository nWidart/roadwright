package com.playroadwright.game.junctions

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.hypot
import kotlin.math.roundToInt
import uniffi.roadwright_native.JunctionLane
import uniffi.roadwright_native.JunctionPoint
import uniffi.roadwright_native.JunctionView
import uniffi.roadwright_native.SignalPhase

// How the junction panel reads what Rust sends. Ported from the iOS
// JunctionSelection.

// The ring nearest the finger. Keep a finger-sized target at every zoom,
// including small streets.
internal fun nearestJunction(stroke: Stroke, points: List<JunctionPoint>): UInt? {
    var reach = 24 / stroke.zoom
    var node: UInt? = null
    for (point in points) {
        val distance = hypot(point.x - stroke.point.x, point.y - stroke.point.y)
        if (distance <= reach) {
            reach = distance
            node = point.node
        }
    }
    return node
}

// How many roads meet here.
val JunctionView.roadCount: Int get() = lanes.map { it.road }.toSet().size

// 1 for a junction of three roads, 0 for more, as the layouts choose
// their turn lanes.
val JunctionView.turnShape: UInt get() = if (roadCount == 3) 1u else 0u

// Spell out turn names for TalkBack and fonts without the return arrow.
val JunctionView.trafficSummary: String
    get() = demand.replace("←", "Left").replace("↑", "Straight").replace("→", "Right").replace("↩", "U-turn")

// The first lane of each road that comes in: one for each arm.
val JunctionView.approaches: List<JunctionLane> get() = entries.filter { it.index == 0u }

// The lanes that come in, by compass, road and lane.
val JunctionView.entries: List<JunctionLane>
    get() = lanes.filter { it.incoming }
        .sortedWith(compareBy<JunctionLane>({ it.compass }, { it.road }, { it.index }))

// The lanes that leave. Turn indices follow the simulation's exit order.
val JunctionView.exits: List<JunctionLane> get() = lanes.filter { !it.incoming }

// The way the arm points, from north, clockwise. The map's y axis points
// south. Name the arm, not the way the car faces.
val JunctionLane.bearing: Double
    get() {
        val angle = atan2(dy.toDouble(), dx.toDouble()) + (if (incoming) PI else 0.0) + PI / 2
        return (angle + 2 * PI).rem(2 * PI)
    }

val JunctionLane.compass: Int get() = (bearing * 4 / PI).roundToInt() % 8

val JunctionLane.direction: String get() = COMPASS[compass]

// Lanes are numbered from the kerb.
val JunctionLane.label: String get() = if (count > 1u) "$direction · ${index + 1u}" else direction

// Turns first, U-turns last. Keep indices into the original exits. Only
// change the display order.
val JunctionLane.exitOrder: List<Int>
    get() = turns.indices.sortedBy { turns[it] == 0u }

fun SignalPhase.serves(lane: UInt): Boolean = movements.any { it.entry == lane }

val SignalPhase.turnSummary: String
    get() = listOf(1u, 2u, 3u, 0u).filter { it in turns }.joinToString(" · ", transform = ::junctionTurn)

// The name of a turn, by the number Rust gives it.
fun junctionTurn(turn: UInt): String = listOf("U-turn", "Left", "Straight", "Right")[turn.toInt()]

private val COMPASS = listOf("North", "NE", "East", "SE", "South", "SW", "West", "NW")

// One sign or lamp. Rust sends kind, x, y, angle, elevation and lane for
// every sign or lamp.
class JunctionControl(values: FloatArray, at: Int) {
    val kind: Int = values[at].toInt()
    val point = Point(values[at + 1].toDouble(), values[at + 2].toDouble())

    companion object {
        const val STRIDE = 6
    }
}
