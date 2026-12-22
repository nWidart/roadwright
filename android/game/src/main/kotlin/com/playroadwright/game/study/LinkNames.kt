package com.playroadwright.game.study

import com.playroadwright.game.map.Point
import kotlin.math.abs

// The names on the freight links of a picked building.
object LinkNames {
    // How far a name may move up or down from its link to find room.
    private val SHIFTS = doubleArrayOf(0.0, -19.0, 38.0, -38.0, 57.0)

    // Keep neighbours apart, even along a row of shops, and leave out a name
    // that finds no room. A name that is off the screen takes none. Places
    // are in points of the screen.
    fun places(middles: List<Point?>): List<Point?> {
        val taken = mutableListOf<Point>()
        return middles.map { middle ->
            if (middle == null) return@map null
            SHIFTS.map { Point(middle.x, middle.y + it) }
                .firstOrNull { place -> taken.all { abs(place.x - it.x) > 180 || abs(place.y - it.y) > 17 } }
                ?.also(taken::add)
        }
    }

    // The same words once, for the ear.
    fun spoken(names: List<String?>): List<String> =
        names.filterNotNull().groupingBy { it }.eachCount().map { (name, count) -> if (count == 1) name else "$name, $count links" }
}
