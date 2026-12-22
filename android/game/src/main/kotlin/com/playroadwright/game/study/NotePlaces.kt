package com.playroadwright.game.study

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point

// Which labels on new roads show, all in points of the screen.
object NotePlaces {
    // Centred over its road, clear of the tail.
    fun box(point: Point, width: Double, height: Double): Bounds =
        Bounds.of(point.x - width / 2, point.y - 9 - height, width, height)

    // Whether each of `boxes` shows. The newest is the last and comes first.
    // None covers another, or what is in `taken`, or a plot, which `covers`
    // tells. Far out only `most` show, and then a label must be whole.
    fun shown(
        boxes: List<Bounds>, screen: Bounds, taken: List<Bounds>, most: Int?, covers: (Bounds) -> Boolean,
    ): List<Boolean> {
        val full = taken.toMutableList()
        val result = BooleanArray(boxes.size)
        var left = most ?: Int.MAX_VALUE
        for (i in boxes.indices.reversed()) {
            if (left <= 0) break
            val box = boxes[i]
            val inSight = if (most == null) screen.intersects(box) else screen.contains(box)
            if (!inSight || full.any(box::intersects) || covers(box)) continue
            full += box
            left -= 1
            result[i] = true
        }
        return result.toList()
    }
}
