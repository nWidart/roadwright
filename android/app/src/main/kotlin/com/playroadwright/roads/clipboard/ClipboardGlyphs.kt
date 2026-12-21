package com.playroadwright.roads.clipboard

import com.playroadwright.shared.Glyph
import com.playroadwright.shared.ring

// The glyphs of the clipboard.
private val copyArea = Glyph(
    floatArrayOf(8f, 3.5f, 20.5f, 3.5f, 20.5f, 16f, 8f, 16f, 8f, 3.5f),
    floatArrayOf(5f, 8f, 3.5f, 8f, 3.5f, 20.5f, 16f, 20.5f, 16f, 19f))
private val paste = Glyph(
    floatArrayOf(9f, 4.5f, 5f, 4.5f, 5f, 21f, 19f, 21f, 19f, 4.5f, 15f, 4.5f),
    floatArrayOf(9f, 6.5f, 9f, 3f, 15f, 3f, 15f, 6.5f, 9f, 6.5f),
    floatArrayOf(8.5f, 11f, 15.5f, 11f), floatArrayOf(8.5f, 15f, 15.5f, 15f))
private val off = Glyph(ring(12f, 12f, 8f))
private val on = Glyph(ring(12f, 12f, 8f), floatArrayOf(8f, 12.5f, 11f, 15.5f, 16.5f, 9f))

// Copy area, in the road catalogue's Tools tab: one box over another.
val Glyph.Companion.CLIPBOARD_COPY_AREA: Glyph get() = copyArea

// Paste previous copy: a clipboard.
val Glyph.Companion.CLIPBOARD_PASTE: Glyph get() = paste

// A filter of the selection, on with a tick or off.
val Glyph.Companion.CLIPBOARD_ON: Glyph get() = on
val Glyph.Companion.CLIPBOARD_OFF: Glyph get() = off
