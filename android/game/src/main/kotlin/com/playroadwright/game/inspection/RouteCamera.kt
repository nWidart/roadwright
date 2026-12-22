package com.playroadwright.game.inspection

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.fitting
import com.playroadwright.game.towns.Camera

// The room that a card at `sheet` and the bars leave. A card in the right
// half of the screen leaves the room beside it, and any other the room
// above it.
internal fun Camera.Companion.room(sheet: Bounds, center: Point): Bounds {
    val beside = sheet.minX > center.x
    val left = 40.0
    val top = if (beside) 90.0 else 140.0
    return Bounds(
        left, top,
        maxOf(left + 60, (if (beside) sheet.minX else 2 * center.x) - 40),
        maxOf(top + 60, (if (beside) 2 * center.y - 90 else sheet.minY) - 40))
}

// The camera that shows a whole route, x and y in turn, in that room.
fun Camera.showing(route: List<Float>, sheet: Bounds, center: Point): Camera {
    if (route.size < 4) return this
    val xs = route.indices.step(2).map { route[it].toDouble() }
    val ys = route.indices.step(2).map { route[it + 1].toDouble() }
    val frame = Bounds(xs.min(), ys.min(), xs.max(), ys.max())
    val room = Camera.room(sheet, center)
    val fit = Camera.fitting(frame, room)
    return fit.copy(
        x = fit.x - (room.midX - center.x) / fit.zoom, y = fit.y - (room.midY - center.y) / fit.zoom)
}
