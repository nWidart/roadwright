package com.playroadwright.game.map

import kotlin.math.hypot
import kotlin.math.min

// A place on the map in metres, or on the screen in points.
data class Point(val x: Double, val y: Double)

// A rectangle with its sides along the axes. A plain JVM has no drawing
// types, so the map maths uses this one and the app converts it.
data class Bounds(val minX: Double, val minY: Double, val maxX: Double, val maxY: Double) {
    val width: Double get() = maxX - minX
    val height: Double get() = maxY - minY
    val midX: Double get() = (minX + maxX) / 2
    val midY: Double get() = (minY + maxY) / 2
    // The box of nothing, which meets nothing and adds nothing.
    val isEmpty: Boolean get() = minX > maxX || minY > maxY

    // The right and bottom edges are outside, so two tiles never share a point.
    fun contains(point: Point) = point.x >= minX && point.x < maxX && point.y >= minY && point.y < maxY

    fun contains(other: Bounds) =
        other.minX >= minX && other.maxX <= maxX && other.minY >= minY && other.maxY <= maxY

    // A line has no height, and still meets what it crosses.
    fun intersects(other: Bounds) =
        minX <= other.maxX && other.minX <= maxX && minY <= other.maxY && other.minY <= maxY

    // Shrink each side by this much. A negative number grows it.
    fun inset(dx: Double, dy: Double) = Bounds(minX + dx, minY + dy, maxX - dx, maxY - dy)

    fun offset(dx: Double, dy: Double) = Bounds(minX + dx, minY + dy, maxX + dx, maxY + dy)

    // The box around both. Null when both are empty.
    fun union(other: Bounds?): Bounds? = when {
        other == null || other.isEmpty -> takeUnless { isEmpty }
        isEmpty -> other
        else -> Bounds(
            minOf(minX, other.minX), minOf(minY, other.minY), maxOf(maxX, other.maxX), maxOf(maxY, other.maxY))
    }

    // The shared part, or null when the two share no area.
    fun intersection(other: Bounds): Bounds? {
        val shared = Bounds(
            maxOf(minX, other.minX), maxOf(minY, other.minY), minOf(maxX, other.maxX), minOf(maxY, other.maxY))
        return shared.takeIf { it.width > 0 && it.height > 0 }
    }

    companion object {
        // What Swift calls a null rectangle: the box of a line with no points.
        val EMPTY = Bounds(
            Double.POSITIVE_INFINITY, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, Double.NEGATIVE_INFINITY)

        fun of(x: Double, y: Double, width: Double, height: Double) = Bounds(x, y, x + width, y + height)

        // A square around a point.
        fun around(x: Double, y: Double, radius: Double) = Bounds(x - radius, y - radius, x + radius, y + radius)
    }
}

// The box around a line of x and y pairs. Empty for a line with no points.
internal fun FloatArray.bounds(): Bounds {
    if (size < 2) return Bounds.EMPTY
    var minX = this[0]
    var minY = this[1]
    var maxX = minX
    var maxY = minY
    for (i in 2 until size - 1 step 2) {
        minX = minOf(minX, this[i])
        maxX = maxOf(maxX, this[i])
        minY = minOf(minY, this[i + 1])
        maxY = maxOf(maxY, this[i + 1])
    }
    return Bounds(minX.toDouble(), minY.toDouble(), maxX.toDouble(), maxY.toDouble())
}

// How far the point is from an open line.
internal fun distance(line: FloatArray, x: Double, y: Double): Double {
    if (line.size < 2) return Double.POSITIVE_INFINITY
    var nearest = hypot(x - line[0], y - line[1])
    for (k in 2 until line.size - 1 step 2) {
        val ax = line[k - 2].toDouble()
        val ay = line[k - 1].toDouble()
        val dx = line[k] - ax
        val dy = line[k + 1] - ay
        val length = dx * dx + dy * dy
        val t = if (length == 0.0) 0.0 else (((x - ax) * dx + (y - ay) * dy) / length).coerceIn(0.0, 1.0)
        nearest = min(nearest, hypot(x - ax - t * dx, y - ay - t * dy))
    }
    return nearest
}
