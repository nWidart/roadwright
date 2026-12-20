package com.playroadwright.game

// One tile of the land around the town, counted from the middle one.
// Ported from the iOS LandGrid.
data class LandTile(val x: Int, val y: Int) {
    // A letter for the column and a number for the row, as on a map.
    fun name(radius: Int): String = "${'A' + (x + radius)}${y + radius + 1}"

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
