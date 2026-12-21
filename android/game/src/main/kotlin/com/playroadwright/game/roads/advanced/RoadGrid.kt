package com.playroadwright.game.roads.advanced

import com.playroadwright.game.map.Point
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.math.sin
import uniffi.roadwright_native.RoadEdit

// The first two taps set a baseline. Rust fits blocks to it and lays out
// the cross streets when the player chooses the far edge. Ported from the
// iOS `RoadGrid`.
data class RoadGrid(val origin: Point? = null, val axis: Point? = null, val hover: Point? = null) {
    // The grid after a touch at `at`, and whether the touch counts: a first
    // side shorter than 12 m does not. The side turns in steps of 15°.
    fun point(at: Point, ended: Boolean): Pair<RoadGrid, Boolean> {
        val origin = origin ?: return copy(origin = if (ended) at else null, hover = if (ended) null else at) to true
        val dx = at.x - origin.x
        val dy = at.y - origin.y
        val distance = hypot(dx, dy)
        val step = PI / 12
        val angle = floor(atan2(dy, dx) / step + 0.5) * step
        val end = Point(origin.x + cos(angle) * distance, origin.y + sin(angle) * distance)
        val next = copy(hover = if (ended) null else end)
        if (distance < 12) return next to false
        return (if (ended) next.copy(axis = end) else next) to true
    }

    // Show one cross street at each block boundary, as in the web preview.
    fun guide(block: Int): List<Point> {
        val origin = origin ?: return listOfNotNull(hover)
        val end = axis ?: hover ?: return listOf(origin)
        val dx = end.x - origin.x
        val dy = end.y - origin.y
        val distance = hypot(dx, dy)
        if (distance < 1) return listOf(origin)
        val count = maxOf(1, minOf(16, (distance / block).roundToInt()))
        return (0..count).map { i ->
            val t = (i * block) / distance
            Point(origin.x + t * dx, origin.y + t * dy)
        }
    }

    fun edit(to: Point, block: Int): RoadEdit? {
        val origin = origin ?: return null
        val axis = axis ?: return null
        return RoadEdit.Grid(
            origin.x.toFloat(), origin.y.toFloat(), axis.x.toFloat(), axis.y.toFloat(),
            to.x.toFloat(), to.y.toFloat(), block.toFloat())
    }

    val hint: String
        get() = when {
            origin == null -> "Tap a corner of the grid"
            axis == null -> "Tap the other end of the first side"
            else -> "Hold to preview the far edge · Lift to build"
        }
}
