package com.playroadwright.game.progression

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.MapPaths
import uniffi.roadwright_native.QueueAdvice

// The longest queue, for one opening of the overview. `Progress.review`
// reads it once. Only an edit by the player takes it away: a home that grows
// makes a new map too, and must not move the rows below the queue while a
// finger is on its way to them.
class QueueReview {
    // `town` counts the towns opened. The revision of the map goes up with
    // each edit, and only then.
    private class Reading(val advice: QueueAdvice?, val town: Int, val revision: UInt)

    private var reading by mutableStateOf<Reading?>(null)

    internal fun read(town: Int) = reading?.town == town

    internal fun set(advice: QueueAdvice?, town: Int, map: MapPaths) {
        reading = Reading(advice, town, map.snapshot.revision)
    }

    internal fun current(town: Int, map: MapPaths?): QueueAdvice? =
        reading?.takeIf { it.town == town && it.revision == map?.snapshot?.revision }?.advice
}
