package com.playroadwright.game.map

import kotlin.math.hypot

// Keep the lens on the same side as the finger moves. At an edge, let
// it get smaller before switching sides. Leave room for the draft too.
// Everything is in screen points.
class Magnifier private constructor(val side: Side, val center: Point, val frame: Bounds) {
    enum class Side { ABOVE, BELOW, LEFT, RIGHT }

    private fun covers(line: List<Point>, radius: Double): Boolean {
        for ((a, b) in line.zipWithNext()) {
            val dx = b.x - a.x
            val dy = b.y - a.y
            val x = center.x - a.x
            val y = center.y - a.y
            val t = minOf(1.0, maxOf(0.0, (x * dx + y * dy) / maxOf(0.001, dx * dx + dy * dy)))
            if (hypot(x - t * dx, y - t * dy) < radius) return true
        }
        return false
    }

    companion object {
        // How much bigger the map is in the lens.
        const val SCALE = 1.8

        operator fun invoke(
            finger: Point, bounds: Bounds, avoiding: List<List<Point>> = emptyList(), previous: Side? = null,
        ): Magnifier {
            val area = bounds.inset(8.0, 8.0)
            val order = if (bounds.height >= bounds.width) {
                listOf(Side.ABOVE, Side.BELOW, Side.RIGHT, Side.LEFT)
            } else {
                listOf(Side.RIGHT, Side.LEFT, Side.ABOVE, Side.BELOW)
            }
            val limit = minOf(84.0, minOf(area.width, area.height) / 2)
            val minimum = minOf(60.0, limit)
            var best: Magnifier? = null
            var bestScore = Double.NEGATIVE_INFINITY
            for (side in order) {
                val room = when (side) {
                    Side.ABOVE -> finger.y - area.minY
                    Side.BELOW -> area.maxY - finger.y
                    Side.LEFT -> finger.x - area.minX
                    Side.RIGHT -> area.maxX - finger.x
                }
                val radius = minOf(limit, (room - 42) / 2)
                if (radius < minimum) continue
                for (r in listOf(radius, minimum)) {
                    val lens = placed(side, r, finger, area)
                    val blocked = avoiding.any { lens.covers(it, r + 12) }
                    val score = (if (blocked) -r else r) + if (side == previous) 24 else 0
                    if (score > bestScore) {
                        best = lens
                        bestScore = score
                    }
                    if (!blocked || r == minimum) break
                }
            }
            return best ?: placed(order[0], minimum, finger, area)
        }

        private fun placed(side: Side, radius: Double, finger: Point, area: Bounds): Magnifier {
            val x = when (side) {
                Side.LEFT -> finger.x - radius - 42
                Side.RIGHT -> finger.x + radius + 42
                else -> finger.x
            }
            val y = when (side) {
                Side.ABOVE -> finger.y - radius - 42
                Side.BELOW -> finger.y + radius + 42
                else -> finger.y
            }
            val limits = area.inset(radius, radius)
            val center = Point(minOf(limits.maxX, maxOf(limits.minX, x)), minOf(limits.maxY, maxOf(limits.minY, y)))
            return Magnifier(side, center, Bounds.around(center.x, center.y, radius))
        }
    }
}
