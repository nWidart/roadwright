package com.playroadwright.game.map

import com.playroadwright.game.towns.Camera
import kotlin.math.abs

// Where the camera looks. Screen sizes are in points, as on iOS: one point
// is one dp on Android. A zoom of 1 shows one metre as one point.

const val MIN_ZOOM = 0.03
const val MAX_ZOOM = 8.0

// Show all of `frame` inside `bounds`. A frame with no size is shown as
// close as a new town ever is.
fun Camera.Companion.fitting(frame: Bounds, bounds: Bounds): Camera {
    val zoom = minOf(bounds.width / frame.width, bounds.height / frame.height)
    return Camera(frame.midX, frame.midY, if (zoom.isNaN()) 3.0 else zoom.coerceIn(MIN_ZOOM, 3.0))
}

// The camera the map draws with. A saved view wins. A new town is fitted
// into `safe`, the screen without the bars and the cutout, less the room
// that the bar at the bottom takes. `tiles` is the tile list of the map.
fun Camera.Companion.viewing(
    saved: Camera?, opening: Bounds?, tiles: List<Float>?, width: Double, height: Double, safe: Bounds,
): Camera {
    if (saved != null && saved.placed && abs(saved.x) < 1e6 && abs(saved.y) < 1e6) {
        return saved.copy(zoom = saved.zoom.coerceIn(MIN_ZOOM, MAX_ZOOM))
    }
    if (opening != null) {
        val room = Bounds(safe.minX, safe.minY, safe.maxX, safe.minY + maxOf(1.0, safe.height - 100))
        val camera = fitting(opening, room)
        return camera.copy(y = camera.y + (height / 2 - room.midY) / camera.zoom)
    }
    val x = tiles?.get(1) ?: 0f
    val y = tiles?.get(2) ?: 0f
    val size = tiles?.get(3) ?: 1040f
    return Camera(x.toDouble(), y.toDouble(), maxOf(MIN_ZOOM, minOf(width, height) / size))
}

// Move just enough to bring a point out from under a sheet.
fun Camera.revealing(point: Point, sheet: Bounds, center: Point): Camera {
    val at = screen(point, center)
    val margin = sheet.inset(-24.0, -24.0)
    if (!margin.contains(at)) return this
    return if (margin.minX > 0 && at.x - margin.minX < at.y - margin.minY) {
        copy(x = x + (at.x - margin.minX) / zoom)
    } else {
        copy(y = y + (at.y - margin.minY) / zoom)
    }
}

// The place on the map under a point of the screen. `center` is the middle
// of the screen.
fun Camera.world(point: Point, center: Point) =
    Point(x + (point.x - center.x) / zoom, y + (point.y - center.y) / zoom)

// Where a place on the map is on the screen.
fun Camera.screen(place: Point, center: Point) =
    Point(center.x + (place.x - x) * zoom, center.y + (place.y - y) * zoom)

// The part of the map on a view of this size in points.
fun Camera.sees(width: Double, height: Double): Bounds {
    val zoom = maxOf(MIN_ZOOM, zoom)
    return Bounds.of(x - width / zoom / 2, y - height / zoom / 2, width / zoom, height / zoom)
}

// Zoom and keep the ground under `point` where it is.
fun Camera.zoomed(scale: Double, point: Point, center: Point): Camera {
    val anchor = world(point, center)
    val next = (zoom * scale).coerceIn(MIN_ZOOM, MAX_ZOOM)
    return Camera(anchor.x - (point.x - center.x) / next, anchor.y - (point.y - center.y) / next, next)
}

// One step of a pan or a pinch. The fingers, or the middle of two fingers,
// went from `before` to `after`, and moved apart by `scale`.
fun Camera.moved(before: Point, after: Point, scale: Double, center: Point): Camera {
    val next = zoomed(scale, before, center)
    return next.copy(x = next.x - (after.x - before.x) / next.zoom, y = next.y - (after.y - before.y) / next.zoom)
}
