package com.playroadwright

// The glyphs of the road tools.
private val road = Glyph(
    floatArrayOf(7f, 3f, 4f, 21f), floatArrayOf(17f, 3f, 20f, 21f),
    floatArrayOf(12f, 4f, 12f, 7f), floatArrayOf(12f, 10.5f, 12f, 13.5f), floatArrayOf(12f, 17f, 12f, 20f))
private val twoWay = Glyph(
    floatArrayOf(8f, 20f, 8f, 4f), floatArrayOf(4f, 8f, 8f, 4f, 12f, 8f),
    floatArrayOf(16f, 4f, 16f, 20f), floatArrayOf(12f, 16f, 16f, 20f, 20f, 16f))
private val highway = Glyph(
    floatArrayOf(3f, 3f, 3f, 21f), floatArrayOf(21f, 3f, 21f, 21f),
    floatArrayOf(9f, 4f, 9f, 8f), floatArrayOf(9f, 11f, 9f, 13f), floatArrayOf(9f, 16f, 9f, 20f),
    floatArrayOf(15f, 4f, 15f, 8f), floatArrayOf(15f, 11f, 15f, 13f), floatArrayOf(15f, 16f, 15f, 20f))
private val sliders = Glyph(
    floatArrayOf(3f, 6f, 21f, 6f), floatArrayOf(3f, 12f, 21f, 12f), floatArrayOf(3f, 18f, 21f, 18f),
    floatArrayOf(8f, 4f, 8f, 8f), floatArrayOf(16f, 10f, 16f, 14f), floatArrayOf(10f, 16f, 10f, 20f))
private val lock = Glyph(
    floatArrayOf(6f, 11f, 18f, 11f, 18f, 21f, 6f, 21f, 6f, 11f),
    floatArrayOf(8f, 11f, 8f, 7f, 9f, 4.5f, 12f, 3.5f, 15f, 4.5f, 16f, 7f, 16f, 11f))
private val trash = Glyph(
    floatArrayOf(4f, 6f, 20f, 6f), floatArrayOf(9f, 6f, 9f, 3f, 15f, 3f, 15f, 6f),
    floatArrayOf(6f, 6f, 7f, 21f, 17f, 21f, 18f, 6f), floatArrayOf(10f, 10f, 10f, 17f), floatArrayOf(14f, 10f, 14f, 17f))

// The Roads button of the play bar.
val Glyph.Companion.ROAD: Glyph get() = road

// Streets that carry traffic both ways.
val Glyph.Companion.TWO_WAY: Glyph get() = twoWay

// Roads that carry traffic one way.
val Glyph.Companion.ONE_WAY: Glyph get() = Glyph.UP

// Fast roads between towns.
val Glyph.Companion.HIGHWAY: Glyph get() = highway

// The road options.
val Glyph.Companion.SLIDERS: Glyph get() = sliders

// The bulldozer.
val Glyph.Companion.TRASH: Glyph get() = trash

// A road the town has not reached yet.
val Glyph.Companion.LOCK: Glyph get() = lock
