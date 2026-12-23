package com.playroadwright.game.roads

import com.playroadwright.game.Session
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.plans.words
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

// As the web says it, with the levels, the price and how to fix a refusal.
val StreetPreview.summary: String get() = finished?.words ?: note
