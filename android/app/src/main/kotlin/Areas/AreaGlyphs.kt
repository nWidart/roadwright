package com.playroadwright

// The glyphs of Towns & districts, in the 24 by 24 box of Glyph.
internal object AreaGlyphs {
    // A folded map, for the menu row.
    val MAP = Glyph(
        floatArrayOf(3f, 6f, 9f, 3.5f, 15f, 6f, 21f, 3.5f, 21f, 18f, 15f, 20.5f, 9f, 18f, 3f, 20.5f, 3f, 6f),
        floatArrayOf(9f, 3.5f, 9f, 18f), floatArrayOf(15f, 6f, 15f, 20.5f))
    // Rename.
    val PENCIL = Glyph(
        floatArrayOf(4f, 20f, 5f, 15.5f, 16f, 4.5f, 19.5f, 8f, 8.5f, 19f, 4f, 20f), floatArrayOf(13.5f, 7f, 17f, 10.5f))
    // The report.
    val INFO = Glyph(ring(12f, 12f, 8.5f), floatArrayOf(12f, 11f, 12f, 16.5f), floatArrayOf(12f, 7.5f, 12f, 7.6f))
    // A menu that opens downwards or upwards.
    val CHEVRON_DOWN = Glyph(floatArrayOf(7f, 10f, 12f, 15f, 17f, 10f))
    val CHEVRON_UP = Glyph.MORE
}
