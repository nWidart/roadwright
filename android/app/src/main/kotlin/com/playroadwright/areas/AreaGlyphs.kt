package com.playroadwright.areas

import com.playroadwright.shared.Glyph
import com.playroadwright.shared.ring

// The glyphs of Towns & districts, in the 24 by 24 box of Glyph.
internal object AreaGlyphs {
    // A folded map, for the menu row.
    val MAP = Glyph(
        floatArrayOf(3f, 6f, 9f, 3.5f, 15f, 6f, 21f, 3.5f, 21f, 18f, 15f, 20.5f, 9f, 18f, 3f, 20.5f, 3f, 6f),
        floatArrayOf(9f, 3.5f, 9f, 18f), floatArrayOf(15f, 6f, 15f, 20.5f))
    // The report.
    val INFO = Glyph(ring(12f, 12f, 8.5f), floatArrayOf(12f, 11f, 12f, 16.5f), floatArrayOf(12f, 7.5f, 12f, 7.6f))
}
