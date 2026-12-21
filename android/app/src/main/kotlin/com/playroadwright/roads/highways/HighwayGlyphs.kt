package com.playroadwright.roads.highways

import com.playroadwright.shared.Glyph
import com.playroadwright.shared.ring

// The glyphs of the ramps, the roundabout slips and the layouts.
private val exit = Glyph(floatArrayOf(6f, 18f, 18f, 6f), floatArrayOf(9f, 6f, 18f, 6f, 18f, 15f))
private val entrance = Glyph(floatArrayOf(18f, 18f, 6f, 6f), floatArrayOf(15f, 6f, 6f, 6f, 6f, 15f))
private val slips = Glyph(
    floatArrayOf(12f, 2.5f, 21.5f, 12f, 12f, 21.5f, 2.5f, 12f, 12f, 2.5f),
    floatArrayOf(10f, 16f, 10f, 11f, 14f, 11f), floatArrayOf(12f, 9f, 14f, 11f, 12f, 13f))
private val rotate = Glyph(
    ring(12f, 13f, 7f).copyOfRange(0, 2 * 20), floatArrayOf(17.5f, 3.5f, 18.5f, 8.5f, 13.5f, 9f))
private val roundabouts = Glyph(
    ring(12f, 12f, 7f).copyOfRange(0, 2 * 10), ring(12f, 12f, 7f).copyOfRange(2 * 12, 2 * 22),
    floatArrayOf(16f, 18f, 19f, 13f, 22f, 16.5f), floatArrayOf(8f, 6f, 5f, 11f, 2f, 7.5f))
private val turnLanes = Glyph(
    floatArrayOf(15f, 21f, 15f, 12f, 14f, 10f, 12f, 9f, 6f, 9f), floatArrayOf(9f, 5f, 5f, 9f, 9f, 13f))

// Leave the highway.
val Glyph.Companion.HIGHWAY_EXIT: Glyph get() = exit

// Join the highway.
val Glyph.Companion.HIGHWAY_ENTRANCE: Glyph get() = entrance

// Matching turns round a roundabout.
val Glyph.Companion.ROUNDABOUT_SLIPS: Glyph get() = slips

// Turn an interchange.
val Glyph.Companion.LAYOUT_ROTATE: Glyph get() = rotate

// The Layouts tab and its roundabouts.
val Glyph.Companion.LAYOUT_ROUNDABOUTS: Glyph get() = roundabouts

// Left-turn lanes.
val Glyph.Companion.LAYOUT_TURN_LANES: Glyph get() = turnLanes
