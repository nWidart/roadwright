package com.playroadwright.transit

import com.playroadwright.shared.Glyph
import com.playroadwright.shared.ring

// The glyphs of the bus tool.
private val bus = Glyph(
    floatArrayOf(6f, 18f, 5f, 17f, 5f, 5f, 7f, 3f, 17f, 3f, 19f, 5f, 19f, 17f, 18f, 18f, 6f, 18f),
    floatArrayOf(5f, 12f, 19f, 12f), floatArrayOf(8f, 3f, 8f, 6f, 16f, 6f, 16f, 3f),
    floatArrayOf(7.5f, 15f, 8.5f, 15f), floatArrayOf(15.5f, 15f, 16.5f, 15f),
    floatArrayOf(7f, 18f, 7f, 21f), floatArrayOf(17f, 18f, 17f, 21f))
private val plus = Glyph(floatArrayOf(12f, 5f, 12f, 19f), floatArrayOf(5f, 12f, 19f, 12f))
private val more = Glyph(
    ring(12f, 12f, 9f), floatArrayOf(7.5f, 12f, 8f, 12f), floatArrayOf(11.75f, 12f, 12.25f, 12f),
    floatArrayOf(16f, 12f, 16.5f, 12f))
private val pin = Glyph(
    floatArrayOf(12f, 16f, 8f, 11.5f, 7f, 8.5f, 8.5f, 5f, 12f, 3.5f, 15.5f, 5f, 17f, 8.5f, 16f, 11.5f, 12f, 16f),
    ring(12f, 8.5f, 2f), floatArrayOf(5f, 18f, 4f, 21f, 20f, 21f, 19f, 18f))
private val clock = Glyph(ring(12f, 12f, 8.5f), floatArrayOf(12f, 7f, 12f, 12f, 15.5f, 14f))
private val pause = Glyph(floatArrayOf(8.5f, 5f, 8.5f, 19f), floatArrayOf(15.5f, 5f, 15.5f, 19f))

// The Transport button of the play bar and the lines of the manager.
val Glyph.Companion.TRANSIT_BUS: Glyph get() = bus

// A new line.
val Glyph.Companion.TRANSIT_PLUS: Glyph get() = plus

// The menu beside a stop of the route.
val Glyph.Companion.TRANSIT_MORE: Glyph get() = more

// Place a stop on its own.
val Glyph.Companion.TRANSIT_PIN: Glyph get() = pin

// The fleet and the schedule of a line.
val Glyph.Companion.TRANSIT_CLOCK: Glyph get() = clock

// Pause a line.
val Glyph.Companion.TRANSIT_PAUSE: Glyph get() = pause
