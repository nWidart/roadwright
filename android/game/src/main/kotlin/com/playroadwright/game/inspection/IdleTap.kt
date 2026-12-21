package com.playroadwright.game.inspection

import com.playroadwright.game.map.Point
import kotlin.math.hypot

// A finger that may still be a tap. Measure in screen points. A drag stays
// a drag even if it ends where it began.
class IdleTap(origin: Point? = null) {
    var origin: Point? = origin
        private set

    fun cancel() {
        origin = null
    }

    fun accepts(point: Point): Boolean {
        val start = origin ?: return false
        if (hypot(point.x - start.x, point.y - start.y) <= 6) return true
        cancel()
        return false
    }
}
