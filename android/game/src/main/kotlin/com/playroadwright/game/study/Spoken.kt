package com.playroadwright.game.study

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.screen
import com.playroadwright.game.towns.Camera
import uniffi.roadwright_native.LostTimeRing

// A thing that the map only draws, for a screen reader. `box` is where it
// is on the screen, in points. One with a `place` on the map can be brought
// to the middle.
data class Spoken(val words: String, val box: Bounds, val place: Point? = null) {
    companion object {
        // What the map says on a screen `width` by `height` points: the
        // freight of the picked building, the worst junctions, also those
        // off the screen, and the labels in sight.
        fun of(
            rings: List<LostTimeRing>, links: List<String>, notes: List<Pair<String, Bounds>>, camera: Camera,
            width: Double, height: Double,
        ): List<Spoken> = buildList {
            if (links.isNotEmpty()) {
                add(Spoken("Freight of the selected building. " + links.joinToString(". "),
                    Bounds.around(width / 2, height / 2 - 92, 28.0)))
            }
            for (ring in rings) {
                // A place off the screen would never be found, so keep the
                // box at the edge on its side.
                val half = maxOf(24.0, 13 * camera.zoom + 4)
                val place = Point(ring.x.toDouble(), ring.y.toDouble())
                val at = camera.screen(place, Point(width / 2, height / 2))
                val box = Bounds.around(
                    at.x.coerceIn(half, maxOf(half, width - half)), at.y.coerceIn(half, maxOf(half, height - half)), half)
                add(Spoken("${ring.rank}. ${ring.name}, ${ring.label}", box, place))
            }
            for ((words, box) in notes) add(Spoken(words, box))
        }
    }
}
