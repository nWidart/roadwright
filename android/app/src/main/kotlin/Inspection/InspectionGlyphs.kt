package com.playroadwright

import kotlin.math.cos
import kotlin.math.sin

// The glyphs of the inspection card and the letters.

// A ring of short steps round a middle, as a line of x and y pairs.
private fun ring(x: Float, y: Float, radius: Float): FloatArray {
    val ring = FloatArray(2 * 25)
    for (k in 0..24) {
        val angle = 2 * Math.PI * k / 24
        ring[2 * k] = x + radius * cos(angle).toFloat()
        ring[2 * k + 1] = y + radius * sin(angle).toFloat()
    }
    return ring
}

private val less = Glyph(floatArrayOf(7f, 9f, 12f, 14f, 17f, 9f))
private val forward = Glyph(floatArrayOf(9f, 5f, 16f, 12f, 9f, 19f))
private val scope = Glyph(
    ring(12f, 12f, 6.5f), floatArrayOf(12f, 2.5f, 12f, 7f), floatArrayOf(12f, 17f, 12f, 21.5f),
    floatArrayOf(2.5f, 12f, 7f, 12f), floatArrayOf(17f, 12f, 21.5f, 12f))
private val envelope = Glyph(
    floatArrayOf(3f, 6f, 21f, 6f, 21f, 18f, 3f, 18f, 3f, 6f), floatArrayOf(3f, 6f, 12f, 13f, 21f, 6f))
private val heart = Glyph(
    floatArrayOf(
        12f, 20f, 4.5f, 12.5f, 3.5f, 9f, 4.5f, 6.5f, 7f, 5f, 9.5f, 5f, 12f, 7.5f,
        14.5f, 5f, 17f, 5f, 19.5f, 6.5f, 20.5f, 9f, 19.5f, 12.5f, 12f, 20f))
private val house = Glyph(
    floatArrayOf(3f, 11.5f, 12f, 4f, 21f, 11.5f), floatArrayOf(5.5f, 9.5f, 5.5f, 20f, 18.5f, 20f, 18.5f, 9.5f),
    floatArrayOf(10f, 20f, 10f, 14.5f, 14f, 14.5f, 14f, 20f))
private val clock = Glyph(ring(12f, 12f, 8f), floatArrayOf(12f, 7.5f, 12f, 12f, 15f, 14f))
private val ticked = Glyph(ring(12f, 12f, 8f), floatArrayOf(8.5f, 12.5f, 11f, 15f, 15.5f, 9.5f))

// Fold the details away. Glyph.MORE opens them.
val Glyph.Companion.LESS: Glyph get() = less

// Go on to a list entry, or to the next one.
val Glyph.Companion.FORWARD: Glyph get() = forward

// Show a place on the map.
val Glyph.Companion.SCOPE: Glyph get() = scope

val Glyph.Companion.ENVELOPE: Glyph get() = envelope
val Glyph.Companion.HEART: Glyph get() = heart
val Glyph.Companion.HOUSE: Glyph get() = house

// A product a shop still waits for, and one it has.
val Glyph.Companion.WAITING: Glyph get() = clock
val Glyph.Companion.SUPPLIED: Glyph get() = ticked
