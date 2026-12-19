package com.playroadwright

// The glyphs of the road tool.
private val road = Glyph(
    floatArrayOf(7f, 3f, 4f, 21f), floatArrayOf(17f, 3f, 20f, 21f),
    floatArrayOf(12f, 4f, 12f, 7f), floatArrayOf(12f, 10.5f, 12f, 13.5f), floatArrayOf(12f, 17f, 12f, 20f))
private val twoWay = Glyph(
    floatArrayOf(8f, 20f, 8f, 4f), floatArrayOf(4f, 8f, 8f, 4f, 12f, 8f),
    floatArrayOf(16f, 4f, 16f, 20f), floatArrayOf(12f, 16f, 16f, 20f, 20f, 16f))

// The Roads button of the play bar.
val Glyph.Companion.ROAD: Glyph get() = road

// Streets that carry traffic both ways.
val Glyph.Companion.TWO_WAY: Glyph get() = twoWay
