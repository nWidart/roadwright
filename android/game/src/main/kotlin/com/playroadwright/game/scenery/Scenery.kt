package com.playroadwright.game.scenery

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import uniffi.roadwright_native.Coat
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.MapDetails
import uniffi.roadwright_native.RaisedDeck
import uniffi.roadwright_native.SceneryVersion

// What the map draws around the roads and buildings of one TownMap. Rust
// works each part out when it is first asked for, which takes a while in a
// big town: ask away from the main thread. A part may then be of a newer
// town than its map. That is no harm, as another map is on its way by then
// and replaces both.
class Scenery(
    country: Lazy<List<Coat>>, roadside: Lazy<List<Coat>>, trees: Lazy<FloatArray>, decks: Lazy<List<RaisedDeck>>,
    details: Lazy<MapDetails>?,
    // The saved design of each building, and the places of those that closed.
    val designs: List<Int>, val closed: Set<Int>,
) {
    // The fields, water and mountains.
    val country by country
    // The verges and the bridges over water.
    val roadside by roadside
    // For each tree x, y, its radius, its kind and its turn.
    val trees by trees
    val decks by decks
    private val lazyDetails = details
    private val parts: List<Lazy<*>> = listOfNotNull(country, roadside, trees, decks, details)
    // Null on a map with no town behind it.
    val details: MapDetails? get() = lazyDetails?.value

    // Every part is worked out, so that reading one waits for nothing.
    val ready: Boolean get() = parts.all { it.isInitialized() }

    // Work out every part now, on as many threads as there are.
    suspend fun prepare() = coroutineScope {
        for (part in parts) launch(Dispatchers.Default) { part.value }
    }

    companion object {
        // For a map with nothing around its roads and buildings.
        val NONE = Scenery(
            lazyOf(emptyList()), lazyOf(emptyList()), lazyOf(FloatArray(0)), lazyOf(emptyList()), null, emptyList(), emptySet())
    }
}

// Reads the scenery of one game, and keeps each part for as long as what
// it was made from stays the same. Use it where the game is used.
class SceneryReader(val game: Game) {
    private val country = lazy { game.country() }
    private var version: SceneryVersion? = null
    private var last = Scenery.NONE
    private var roadside: Lazy<List<Coat>> = lazyOf(emptyList())
    private var decks: Lazy<List<RaisedDeck>> = lazyOf(emptyList())
    private var trees: Lazy<FloatArray> = lazyOf(FloatArray(0))

    // The scenery of the map that `game.map()` gives now.
    fun read(): Scenery {
        val now = game.sceneryVersion()
        val before = version
        if (before == now) return last
        version = now
        if (before?.roads != now.roads) {
            roadside = lazy { game.roadside().coats }
            decks = lazy { game.raisedDecks().decks }
        }
        if (before?.roads != now.roads || before.buildings != now.buildings) {
            trees = lazy { game.standingTrees().trees }
        }
        last = Scenery(
            country, roadside, trees, decks, lazy { game.mapDetails() }, game.designs(),
            game.closedBuildings().mapTo(HashSet()) { it.toInt() })
        return last
    }
}
