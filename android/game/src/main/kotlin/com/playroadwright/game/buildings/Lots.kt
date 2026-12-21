package com.playroadwright.game.buildings

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

// The top-down art of one building model, as ios/buildings.mjs bakes it from
// the web game's drawing code. Paint the fills in order. All sizes are in
// metres from the middle of the lot, y grows downwards and the entrance
// faces down. iOS shows the lot and one metre around it and cuts off the
// rest.
@Serializable
data class Lot(val width: Float, val depth: Float, val fills: List<Fill>)

// One colour, as 0xRRGGBB, and the polygons it fills. A polygon is a list
// of x and y pairs.
@Serializable
data class Fill(val color: Int, val alpha: Float, val polygons: List<List<Float>>)

// Read lots.json from the app's assets. The lot of a model sits at its
// number in the building catalogue.
fun readLots(json: String): List<Lot> = Json.decodeFromString(json)
