package com.playroadwright.game.roads

import com.playroadwright.game.Session
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt
import uniffi.roadwright_native.RoadChoice
import uniffi.roadwright_native.StreetOptions
import uniffi.roadwright_native.StreetPreview
import uniffi.roadwright_native.StreetShape
import uniffi.roadwright_native.elevationLevel

// The finger chooses the next level. Moving it never changes the pinned end.
data class RoadOptions(
    val startLevel: Int = 0,
    val level: Int = 0,
    val assisted: Boolean = true,
    val smoothTaps: Boolean = true,
    val shortTurn: Boolean = false,
    val holding: Boolean = false,
    val radius: Float = 30f,
    val flipped: Boolean = false,
    val slipLane: Boolean = true,
    val busLanes: UByte = 0u,
    val pinKind: RoadPin.Kind = RoadPin.Kind.START,
) {
    val continuing: Boolean get() = pinKind != RoadPin.Kind.START

    // A held radius needs snapping.
    val holds: Boolean get() = holding && assisted

    val settings: StreetOptions
        get() = StreetOptions(
            level = level, assisted = assisted, shortTurn = shortTurn,
            radius = if (holds) radius else null, flipped = flipped, slipLane = slipLane,
            busLanes = busLanes)

    fun pin(level: Int, kind: RoadPin.Kind = RoadPin.Kind.START) =
        copy(startLevel = level, level = level, pinKind = kind)

    fun restore(pin: RoadPin, oneWay: Boolean) =
        pin(pin.level, pin.kind).copy(flipped = oneWay && pin.flipped)

    fun stop() = copy(flipped = false, pinKind = RoadPin.Kind.START, startLevel = level)

    fun shape(stroke: Stroke, start: Point): StreetShape {
        if (!stroke.dragged) {
            if (shortTurn || holds) return StreetShape.Follow
            return if (smoothTaps) StreetShape.Automatic else StreetShape.Straight
        }
        return stroke.shape(start, holdRadius = holds)
    }

    companion object {
        fun name(level: Int) = if (level == 0) "Ground" else "Level $level"
    }
}

// A road with no lanes the other way.
val RoadChoice.oneWay: Boolean get() = backward.toInt() == 0

// How many bus lanes a street of this kind can have: none, forward, or
// both ways.
val RoadChoice.maxBusLanes: UByte
    get() = when {
        forward < 2u || group == 2u -> 0u
        backward >= 2u -> 2u
        else -> 1u
    }

// Raised roads and ramps open at this city level.
val Session.canElevate: Boolean get() = (status?.level ?: 0u) >= elevationLevel()

val StreetPreview.onGuide: Boolean get() = allowed && (snapped || guides.isNotEmpty())

// Where the finger is: the far end of the line, or its start when the
// street runs back towards the pin.
val StreetPreview.fingerEnd: Point
    get() = if (flipped) Point(line[0].toDouble(), line[1].toDouble())
    else Point(line[line.size - 2].toDouble(), line[line.size - 1].toDouble())

val StreetPreview.summary: String get() = feedback(emptyList())

fun StreetPreview.feedback(roads: List<Float>): String {
    val levels = if (fromLevel == toLevel) {
        if (toLevel == 0) "" else RoadOptions.name(toLevel)
    } else {
        val action = if (toLevel > fromLevel) "Climb" else "Descend"
        "$action from ${RoadOptions.name(fromLevel)} to ${RoadOptions.name(toLevel)}"
    }
    val details = mutableListOf(levels)
    if (allowed) {
        val kinds = (2 until marks.size step 3).map { marks[it] }
        if (note.contains("Radius")) details += "Bend"
        if (5f in kinds) details += "Overpass"
        // Only look for a parallel road when nothing above it applies.
        val gap by lazy { if (paths.isEmpty()) parallelGap(line, roads) else null }
        when {
            3f in kinds || 2f in kinds -> details += "Junction"
            snapped -> details += "Connected"
            gap != null -> details += "Parallel · $gap m apart"
            guides.isNotEmpty() -> details += "Aligned"
        }
    } else {
        details += remedy
    }
    details += note
    return details.filter { it.isNotEmpty() }.joinToString(" · ")
}

private val StreetPreview.remedy: String
    get() = when {
        note.startsWith("Too steep") -> "Extend the ramp or lower the height change"
        note.startsWith("Too tight") -> "Make a wider bend"
        note.startsWith("Too sharp") -> "Meet the road closer to 90°"
        note.startsWith("Too short") -> "Move the end farther away"
        else -> ""
    }

// Only suggest a spacing where straight sections overlap. Use the
// current map so Undo and edits immediately change the suggestion.
fun parallelGap(line: List<Float>, roads: List<Float>): Int? {
    if (line.size != 4) return null
    val dx = line[2] - line[0]
    val dy = line[3] - line[1]
    val length = hypot(dx, dy)
    if (length <= 0) return null
    var best: Float? = null
    var i = 0
    while (i < roads.size) {
        val count = roads[i].toInt()
        val at = i
        i += 3 + count * 2
        if (count != 2) continue
        val ax = roads[at + 3] - line[0]
        val ay = roads[at + 4] - line[1]
        val bx = roads[at + 5] - line[0]
        val by = roads[at + 6] - line[1]
        val gap = abs(dx * ay - dy * ax) / length
        if (gap < 1 || gap > 100 || gap >= (best ?: Float.POSITIVE_INFINITY)) continue
        if (abs(dx * (by - ay) - dy * (bx - ax)) / length >= 0.1f) continue
        val a = ax * dx + ay * dy
        val b = bx * dx + by * dy
        if (maxOf(a, b) > 0 && minOf(a, b) < length * length) best = gap
    }
    return best?.roundToInt()
}
