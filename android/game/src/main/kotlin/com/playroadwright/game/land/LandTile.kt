package com.playroadwright.game.land

import com.playroadwright.game.MapPaths
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import uniffi.roadwright_native.Status

// One tile of the land around the town, counted from the middle one.
// Ported from the iOS LandGrid.
data class LandTile(val x: Int, val y: Int) {
    // A letter for the column and a number for the row, as on a map.
    fun name(radius: Int): String = "${'A' + (x + radius)}${y + radius + 1}"

    // The name in the card of a scouted tile, as Rust writes it.
    val coordinates: String get() = "($x, $y)"

    companion object {
        // The tiles of a list of x and y pairs.
        fun tiles(coordinates: List<Int>): Set<LandTile> =
            (coordinates.indices step 2).map { LandTile(coordinates[it], coordinates[it + 1]) }.toSet()
    }
}

// How many tiles lie on each side of the middle one.
val MapPaths.tileRadius: Int get() = snapshot.tiles[4].toInt()

val MapPaths.tileTokens: Int get() = snapshot.tiles[5].toInt()

val MapPaths.landSummary: String
    get() = when {
        snapshot.unlockable.isEmpty() -> "All tiles open"
        tileTokens == 1 -> "1 token"
        else -> "$tileTokens tokens"
    }

// A town that has grown is offered a second one, as on iOS, until the map
// has two town pins.
fun Status.roomForSecondTown(pins: Int): Boolean = level >= 2u && people > 0u && pins < 2

// How many towns the map pins. It reads the pins' JSON, so keep it per map.
val MapPaths.townPinCount: Int
    get() = runCatching { Json.parseToJsonElement(snapshot.townPins).jsonArray.size }.getOrDefault(0)
