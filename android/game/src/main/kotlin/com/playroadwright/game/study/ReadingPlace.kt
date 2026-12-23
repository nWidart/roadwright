package com.playroadwright.game.study

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point

// Where a reading goes, so that neither the finger nor the hand covers it.
// All in points of the screen.
object ReadingPlace {
    // How far the card keeps from the middle of the finger.
    private const val FINGER = 44.0

    // The part of the map between the bars at the top and those at the
    // bottom, wherever on the screen `bars` are now.
    fun room(screen: Bounds, bars: List<Bounds>): Bounds {
        val (above, below) = bars.partition { it.midY < screen.midY }
        val top = maxOf(screen.minY, above.maxOfOrNull { it.maxY } ?: screen.minY)
        val bottom = minOf(screen.maxY, below.minOfOrNull { it.minY } ?: screen.maxY)
        return Bounds(screen.minX, top, screen.maxX, maxOf(top, bottom))
    }

    // Clear of the bars and of the finger. `target` is what the finger
    // reads. On a phone on its side there is no room over or under the
    // finger, so the card goes beside it. When that is too little as well,
    // the card may cover a bar.
    fun frame(
        width: Double, height: Double, finger: Point, target: Bounds?, clear: Bounds, whole: Bounds = clear,
    ): Bounds {
        val most = maxOf(finger.y - FINGER - clear.minY, clear.maxY - finger.y - FINGER)
        if (height <= most) return inside(width, height, finger, target, clear)
        val left = if (finger.x < clear.midX) finger.x + FINGER else finger.x - width - FINGER
        if (height <= clear.height && left >= clear.minX && left + width <= clear.maxX) {
            return Bounds.of(left, maxOf(clear.minY, minOf(finger.y - height / 2, clear.maxY - height)), width, height)
        }
        return inside(width, height, finger, target, whole)
    }

    private fun inside(width: Double, height: Double, finger: Point, target: Bounds?, room: Bounds): Bounds {
        // Point towards the middle, away from the edge.
        val left = if (finger.x < room.midX) finger.x + 20 else finger.x - width - 20
        val above = minOf(finger.y - FINGER, (target?.minY ?: finger.y) - 10) - height
        val below = maxOf(finger.y + FINGER, (target?.maxY ?: finger.y) + 10)
        // What the finger reads can be longer than the screen. Then the card
        // stays by the finger.
        val near = finger.y - FINGER - height
        val top = if (above >= room.minY) above else if (near >= room.minY) near else below
        return Bounds.of(
            maxOf(room.minX, minOf(left, room.maxX - width)), maxOf(room.minY, minOf(top, room.maxY - height)), width, height)
    }
}
