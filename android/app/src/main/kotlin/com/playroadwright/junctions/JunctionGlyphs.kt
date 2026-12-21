package com.playroadwright.junctions

import com.playroadwright.shared.Glyph
import com.playroadwright.shared.ring

// The glyphs of the junction tool and its panel, in the spirit of the
// iOS symbols that the panel shows.
internal object JunctionGlyphs {
    // The play bar's Junctions button: a road that splits in two.
    val BRANCH = Glyph(
        floatArrayOf(12f, 21f, 12f, 12f, 6f, 6f), floatArrayOf(12f, 12f, 18f, 6f),
        floatArrayOf(6f, 10f, 6f, 6f, 10f, 6f), floatArrayOf(14f, 6f, 18f, 6f, 18f, 10f))
    val LEFT = Glyph(floatArrayOf(16f, 21f, 16f, 12f, 14f, 10f, 6f, 10f), floatArrayOf(10f, 6f, 6f, 10f, 10f, 14f))
    val RIGHT = Glyph(floatArrayOf(8f, 21f, 8f, 12f, 10f, 10f, 18f, 10f), floatArrayOf(14f, 6f, 18f, 10f, 14f, 14f))
    val U_TURN = Glyph(
        floatArrayOf(16f, 21f, 16f, 9f, 15f, 6f, 12f, 4.5f, 9f, 6f, 8f, 9f, 8f, 16f),
        floatArrayOf(4.5f, 12.5f, 8f, 16f, 11.5f, 12.5f))
    val MINUS = Glyph(floatArrayOf(6f, 12f, 18f, 12f))
    val PLUS = Glyph(floatArrayOf(12f, 6f, 12f, 18f), floatArrayOf(6f, 12f, 18f, 12f))
    val EARLIER = Glyph(floatArrayOf(19f, 12f, 5f, 12f), floatArrayOf(11f, 6f, 5f, 12f, 11f, 18f))
    val LATER = Glyph(floatArrayOf(5f, 12f, 19f, 12f), floatArrayOf(13f, 6f, 19f, 12f, 13f, 18f))
    val ALLOWED = Glyph(ring(12f, 12f, 9f), floatArrayOf(8f, 12.5f, 11f, 15.5f, 16.5f, 9f))
    val OFF = Glyph(ring(12f, 12f, 9f))
    val NO_SIGN = Glyph(ring(12f, 12f, 9f), floatArrayOf(8f, 12f, 16f, 12f))
    val WARNING = Glyph(
        floatArrayOf(12f, 3.5f, 21.5f, 20f, 2.5f, 20f, 12f, 3.5f), floatArrayOf(12f, 9.5f, 12f, 14f),
        floatArrayOf(12f, 16.8f, 12f, 17.2f))
    val OPEN = Glyph(ring(12f, 12f, 9f), floatArrayOf(10.5f, 8f, 14.5f, 12f, 10.5f, 16f))
}
