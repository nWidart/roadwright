package com.playroadwright.game.map

import kotlin.math.ceil
import kotlin.math.sqrt

// One image of part of the map: the ground it shows and its size in pixels.
// Each detail image has the same pixel budget as the whole-town overview.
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

        fun detail(world: Bounds, visible: Bounds, scale: Double): MapImageRegion? {
            val area = visible.intersection(world) ?: return null
            // Split spare pixels between room to pan and room to zoom in.
            // Leave one pixel per side for rounding the bitmap dimensions up.
            val room = (SIDE - 1) / sqrt(area.width * area.height * scale * scale)
            if (room < 1) return null
            val factor = minOf(1.25, sqrt(room))
            val extra = (factor - 1) / 2
            val crop = area.inset(-area.width * extra, -area.height * extra).intersection(world) ?: return null
            val width = ceil(crop.width * scale * factor)
            val height = ceil(crop.height * scale * factor)
            if (width * height > SIDE.toDouble() * SIDE) return null
            return MapImageRegion(crop, width.toInt(), height.toInt())
        }
    }
}
