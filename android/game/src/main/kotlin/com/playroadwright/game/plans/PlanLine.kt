package com.playroadwright.game.plans

import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// The line of a planned road, with a height in levels at each point. The
// rules are those of the web's map/decks.ts and map/strips.ts. `points`
// has x, y and a height for each point, in metres and levels.
class PlanLine private constructor(val points: FloatArray) {
    val count: Int get() = points.size / 3

    // The parts of one shade, each with the height it is drawn at.
    class Run(val line: FloatArray, val height: Float)

    val levels: IntRange
        get() {
            var low = Float.MAX_VALUE
            var high = 0f
            for (i in 2 until points.size step 3) {
                low = min(low, points[i])
                high = max(high, points[i])
            }
            return if (points.isEmpty()) 0..0 else level(low)..level(high)
        }

    // The line without its heights.
    fun flat(): FloatArray = FloatArray(2 * count) { points[it / 2 * 3 + it % 2] }

    // Where its shadow falls: further to the south east the higher it is.
    fun shadow(): FloatArray = FloatArray(2 * count) { points[it / 2 * 3 + it % 2] + points[it / 2 * 3 + 2] * FALL }

    // The line this far to the right, with its corners on the bisectors, so
    // that it keeps its distance from both sides of a corner.
    fun moved(distance: Float): PlanLine {
        if (distance == 0f) return this
        val made = points.copyOf()
        var beforeX = 0f
        var beforeY = 0f
        for (i in 0 until count) {
            val at = 3 * i
            var nextX = 0f
            var nextY = 0f
            if (i + 1 < count) {
                val dx = points[at + 3] - points[at]
                val dy = points[at + 4] - points[at + 1]
                val length = hypot(dx, dy)
                nextX = -dy / length
                nextY = dx / length
            }
            val end = i == 0 || i + 1 == count
            val scale = if (end) distance else distance / max(0.5f, 1 + beforeX * nextX + beforeY * nextY)
            made[at] += (beforeX + nextX) * scale
            made[at + 1] += (beforeY + nextY) * scale
            beforeX = nextX
            beforeY = nextY
        }
        return PlanLine(made)
    }

    // The parts drawn at one level. Where the line goes from one level to
    // the next, both parts run to the place between them.
    fun stretches(level: Int): List<PlanLine> {
        val found = mutableListOf<MutableList<Float>>()
        var open = false
        for (at in 0 until points.size - 3 step 3) {
            val a = points[at + 2]
            val b = points[at + 5]
            val start = level(a)
            val end = level(b)
            if (level < min(start, end) || level > max(start, end)) continue
            fun cut(side: Int): Float {
                val lower = if (side < level) level - 1 else level
                val height = if (lower == 0) RAISED_FROM else lower + 0.5f
                return (height - a) / (b - a)
            }
            if (!open) {
                found += mutableListOf<Float>()
                found.last().place(at, if (start == level) 0f else cut(start))
            }
            found.last().place(at, if (end == level) 1f else cut(end))
            open = end == level
        }
        return found.map { PlanLine(it.toFloatArray()) }
    }

    // The point this far from the one at `at` to the next.
    private fun MutableList<Float>.place(at: Int, t: Float) {
        for (i in 0 until 3) add(points[at + i] + (points[at + 3 + i] - points[at + i]) * t)
    }

    // The road gets lighter or darker as it climbs. A straight ramp has a
    // point only at each end, so put in more.
    fun runs(): List<Run> {
        if (count < 2) return emptyList()
        val found = mutableListOf<Run>()
        var line = mutableListOf(points[0], points[1])
        var shade = shade(points[2])
        fun close(next: Float) {
            // Two square ends that only touch show a hairline of what is below.
            if (line.size >= 4) found += Run(line.toFloatArray().also { if (found.isNotEmpty()) it.startEarlier() }, shade)
            line = mutableListOf(line[line.size - 2], line[line.size - 1])
            shade = next
        }
        for (at in 0 until points.size - 3 step 3) {
            val steps = max(1, ceil(abs(points[at + 5] - points[at + 2]) / SHADE).toInt())
            for (i in 1..steps) {
                val t = i / steps.toFloat()
                line += points[at] + (points[at + 3] - points[at]) * t
                line += points[at + 1] + (points[at + 4] - points[at + 1]) * t
                val next = shade(points[at + 2] + (points[at + 5] - points[at + 2]) * t)
                if (next != shade) close(next)
            }
        }
        close(shade)
        return found
    }

    private fun FloatArray.startEarlier() {
        val dx = this[2] - this[0]
        val dy = this[3] - this[1]
        val length = max(0.001f, hypot(dx, dy))
        this[0] -= dx / length * OVERLAP
        this[1] -= dy / length * OVERLAP
    }

    // Visit a place every so many metres along the line: where it is, its
    // height and the direction there.
    inline fun walk(first: Float, every: Float, visit: (x: Float, y: Float, height: Float, dx: Float, dy: Float) -> Unit) {
        var next = first
        var done = 0f
        for (at in 0 until points.size - 3 step 3) {
            val dx = points[at + 3] - points[at]
            val dy = points[at + 4] - points[at + 1]
            val length = hypot(dx, dy)
            if (length == 0f) continue
            while (next <= done + length) {
                val t = (next - done) / length
                visit(
                    points[at] + dx * t, points[at + 1] + dy * t, points[at + 2] + (points[at + 5] - points[at + 2]) * t,
                    dx / length, dy / length)
                next += every
            }
            done += length
        }
    }

    companion object {
        // How far a shadow falls to the south east for each level, m.
        const val FALL = 2.6f
        const val HIGHEST = 2
        // Lower than this, a road is drawn on the ground.
        private const val RAISED_FROM = 0.02f
        private const val SHADE = 0.1f
        private const val OVERLAP = 0.3f

        fun of(line: List<Float>, heights: List<Float>, shift: Float = 0f): PlanLine {
            val points = FloatArray(line.size / 2 * 3)
            var size = 0
            for (i in 0 until line.size / 2) {
                val x = line[2 * i]
                val y = line[2 * i + 1]
                // Two points in one place have no direction.
                if (size > 0 && hypot(x - points[size - 3], y - points[size - 2]) < 0.001f) continue
                points[size++] = x
                points[size++] = y
                points[size++] = heights.getOrElse(i) { 0f }
            }
            return PlanLine(points.copyOf(size)).moved(shift)
        }

        fun level(height: Float): Int = if (height < RAISED_FROM) 0 else height.roundToInt().coerceIn(1, HIGHEST)

        private fun shade(height: Float) = (height / SHADE).roundToInt() * SHADE
    }
}
