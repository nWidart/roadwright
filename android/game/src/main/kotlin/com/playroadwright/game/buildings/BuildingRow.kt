package com.playroadwright.game.buildings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke

// Buildings going up along a road under one slide of the finger. Each slide
// has its own, so work that is still waiting for one slide never takes the
// places of the next. A finger that rests first aims one building instead,
// which goes up when it lifts.
class BuildingRow internal constructor(val model: UInt, start: Point) {
    // Places the finger passed that Rust has not tried yet.
    private val path = mutableListOf(start)

    // The name, then how many are up.
    var words by mutableStateOf("")
        internal set

    internal fun pass(place: Point) {
        path += place
    }

    // Every place counts, also those that came while Rust was busy.
    internal fun take(): List<Point> = path.toList().also { path.clear() }
}

// The finger left at once, without resting to aim.
val Stroke.slides: Boolean get() = dragged && !placingPin
