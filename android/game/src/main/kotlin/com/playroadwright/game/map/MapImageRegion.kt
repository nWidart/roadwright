package com.playroadwright.game.map

import kotlin.math.ceil
import kotlin.math.sqrt

// One image of part of the map: the ground it shows and its size in pixels.
// A detail image has the same pixel budget as the whole-town overview, or
// more on a screen that needs it.
data class MapImageRegion(val world: Bounds, val width: Int, val height: Int) {
    fun covers(rect: Bounds, scale: Double) =
        world.contains(rect) && world.width * scale <= width && world.height * scale <= height

    companion object {
        const val SIDE = 2560

        // The order to show images in: first one that is sharp on the whole
        // screen, then those that are sharp where they reach. One image
        // alone leaves no edges on the map.
        fun sharpest(visible: Bounds, scale: Double): Comparator<MapImageRegion> = compareBy(
            { !it.covers(visible, scale) },
            { !it.covers(it.world.intersection(visible) ?: visible, scale) },
        )

        // The image of what is on screen, with room to pan and to zoom in, or
        // null when no phone could hold it.
        fun detail(world: Bounds, visible: Bounds, scale: Double): MapImageRegion? {
            val area = visible.intersection(world) ?: return null
            val room = room(area, scale) ?: return null
            val extra = (room.pan - 1) / 2
            val crop = area.inset(-area.width * extra, -area.height * extra).intersection(world) ?: return null
            return MapImageRegion(
                crop, ceil(crop.width * scale * room.zoom).toInt(), ceil(crop.height * scale * room.zoom).toInt())
        }

        // The image of just this part of the map, or null when no phone could
        // hold it.
        fun exact(area: Bounds, scale: Double): MapImageRegion? {
            val width = area.width * scale
            val height = area.height * scale
            return if (width * height > LARGEST) null else MapImageRegion(area, ceil(width).toInt(), ceil(height).toInt())
        }

        // What is on screen and a little more, or null where there is no
        // town. Once an image no longer covers this, a pan is about to run
        // out of it. An image from `detail` always covers more than this.
        fun ahead(world: Bounds, visible: Bounds, scale: Double): Bounds? {
            val area = visible.intersection(world) ?: return null
            val pan = room(area, scale)?.pan ?: 1.0
            val extra = minOf(AHEAD, (pan - 1) / 4)
            return area.inset(-area.width * extra, -area.height * extra).intersection(world)
        }

        // How many times wider an image is than the screen, and then how many
        // times sharper. Pans come first when pixels are short: a pinch waits
        // for its end anyway.
        private class Room(val pan: Double, val zoom: Double)

        private fun room(area: Bounds, scale: Double): Room? {
            val width = area.width * scale
            val height = area.height * scale
            val pixels = width * height
            if (pixels > LARGEST) return null
            val most = maxOf(SIDE.toDouble() * SIDE, pixels * SPARE)
            // Leave one pixel per side for rounding the image's size up:
            // (width × room + 1) × (height × room + 1) = most.
            val sides = width + height
            val room = (sqrt(sides * sides + 4 * pixels * (most - 1)) - sides) / (2 * pixels)
            val pan = room.coerceIn(1.0, MOST)
            return Room(pan, (room / pan).coerceIn(1.0, MOST))
        }

        // The most room to pan and to zoom in.
        private const val MOST = 1.25
        // How many times the pixels of a big screen an image may have.
        private const val SPARE = 1.15
        // The most pixels of a screen. One of 3840 × 2160 has fewer.
        private const val LARGEST = 9e6
        // The share of the screen that a pan may come near the edge of an
        // image before the next one is painted.
        private const val AHEAD = 0.05
    }
}
