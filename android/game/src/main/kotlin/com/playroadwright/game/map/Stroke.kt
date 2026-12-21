package com.playroadwright.game.map

import kotlin.math.abs
import kotlin.math.hypot
import uniffi.roadwright_native.StreetShape

// A stroke is measured in world coordinates. Finger tolerances stay the
// same size on screen at every zoom. A stroke never changes: each move
// makes a new one, so a queued touch keeps the stroke it was sent with.
class Stroke private constructor(
    val origin: Point,
    val zoom: Double,
    val point: Point,
    val placingPin: Boolean,
    val drawsFromOrigin: Boolean,
    val dragged: Boolean,
    val trace: List<Point>,
) {
    constructor(point: Point, zoom: Double) : this(point, zoom, point, false, false, false, emptyList())

    // A wider inspection tap must never change where construction snaps.
    val inspectionReach: Float get() = minOf(36.0, maxOf(3.0, 22 / zoom)).toFloat()
    val reach: Float get() = minOf(36.0, maxOf(3.0, 16 / zoom)).toFloat()

    // The finger was held still. It now aims a start and cannot draw from
    // where it began.
    fun placingPin() = Stroke(origin, zoom, point, true, drawsFromOrigin, dragged, trace)

    fun moved(next: Point): Stroke {
        val travel = hypot(next.x - origin.x, next.y - origin.y) * zoom
        val dragged = dragged || travel > 6
        // Once drawing, returning to the start cancels instead of moving the pin.
        val direct = drawsFromOrigin || travel > 22 && !placingPin
        if (!dragged) return Stroke(origin, zoom, next, placingPin, direct, false, trace)
        // Keep long, slow drags cheap even on a high refresh rate display.
        val kept = if (trace.size >= 128) trace.filterIndexed { i, _ -> i % 2 == 0 } else trace
        return Stroke(origin, zoom, next, placingPin, direct, true, kept + next)
    }

    fun near(start: Point): Boolean = hypot(point.x - start.x, point.y - start.y) * zoom < 14

    fun shape(from: Point, holdRadius: Boolean = false): StreetShape {
        if (!dragged) return StreetShape.Straight
        if (hypot(origin.x - from.x, origin.y - from.y) * zoom > 22) {
            return StreetShape.Bend(origin.x.toFloat(), origin.y.toFloat())
        }
        if (holdRadius) return StreetShape.Follow
        // On open ground a stroke can have no incoming road to follow.
        // Pull the curve through the middle of a deliberately bowed drag.
        val dx = point.x - from.x
        val dy = point.y - from.y
        val length = hypot(dx, dy)
        if (length <= 0) return StreetShape.Follow
        val offset = halfwayOffset(from, dx / length, dy / length, length / 2)
        if (abs(offset) * zoom <= 5) return StreetShape.Follow
        val pull = minOf(1.4, maxOf(-1.4, 2 * offset / length))
        return StreetShape.Bend((from.x + dx / 2 - dy * pull).toFloat(), (from.y + dy / 2 + dx * pull).toFloat())
    }

    // Measure the bow where the finger crosses the perpendicular bisector.
    // Interpolate between touches so sparse samples still give the same bend.
    private fun halfwayOffset(from: Point, dx: Double, dy: Double, halfway: Double): Double {
        var previousAlong = 0.0
        var previousOffset = 0.0
        for (sample in trace) {
            val x = sample.x - from.x
            val y = sample.y - from.y
            val along = x * dx + y * dy
            val offset = y * dx - x * dy
            if (along >= halfway) {
                val t = (halfway - previousAlong) / (along - previousAlong)
                return previousOffset + t * (offset - previousOffset)
            }
            previousAlong = along
            previousOffset = offset
        }
        return 0.0
    }
}
