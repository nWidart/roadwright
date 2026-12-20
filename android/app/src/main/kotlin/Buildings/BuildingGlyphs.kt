package com.playroadwright

import kotlin.math.cos
import kotlin.math.sin

// The glyphs of the building tool.
private val house = Glyph(
    floatArrayOf(3.5f, 11.5f, 12f, 4f, 20.5f, 11.5f), floatArrayOf(6f, 10f, 6f, 20f, 18f, 20f, 18f, 10f),
    floatArrayOf(10f, 20f, 10f, 15f, 14f, 15f, 14f, 20f))
private val shop = Glyph(
    floatArrayOf(4f, 4f, 20f, 4f, 21.5f, 9.5f, 2.5f, 9.5f, 4f, 4f), floatArrayOf(5f, 10f, 5f, 20f, 19f, 20f, 19f, 10f),
    floatArrayOf(9f, 20f, 9f, 14f, 15f, 14f, 15f, 20f))
private val office = Glyph(
    floatArrayOf(4f, 20f, 4f, 5f, 12f, 3f, 12f, 20f), floatArrayOf(12f, 9f, 20f, 9f, 20f, 20f),
    floatArrayOf(2f, 20f, 22f, 20f), floatArrayOf(7f, 8f, 9f, 8f), floatArrayOf(7f, 12f, 9f, 12f),
    floatArrayOf(7f, 16f, 9f, 16f), floatArrayOf(15f, 13f, 17f, 13f), floatArrayOf(15f, 16f, 17f, 16f))
private val factory = Glyph(
    floatArrayOf(2f, 20f, 22f, 20f), floatArrayOf(3f, 20f, 3f, 11f, 9f, 14.5f, 9f, 11f, 15f, 14.5f, 15f, 4f, 19f, 4f, 19f, 20f),
    floatArrayOf(6f, 17f, 7f, 17f), floatArrayOf(11f, 17f, 12f, 17f))
private val move = Glyph(
    floatArrayOf(12f, 3f, 12f, 21f), floatArrayOf(3f, 12f, 21f, 12f),
    floatArrayOf(9f, 6f, 12f, 3f, 15f, 6f), floatArrayOf(9f, 18f, 12f, 21f, 15f, 18f),
    floatArrayOf(6f, 9f, 3f, 12f, 6f, 15f), floatArrayOf(18f, 9f, 21f, 12f, 18f, 15f))
private val trash = Glyph(
    floatArrayOf(4f, 6.5f, 20f, 6.5f), floatArrayOf(9f, 6.5f, 9f, 3.5f, 15f, 3.5f, 15f, 6.5f),
    floatArrayOf(6f, 6.5f, 7f, 21f, 17f, 21f, 18f, 6.5f), floatArrayOf(10f, 10f, 10f, 17.5f),
    floatArrayOf(14f, 10f, 14f, 17.5f))
private val copy = Glyph(
    floatArrayOf(8f, 8f, 8f, 4f, 20f, 4f, 20f, 16f, 16f, 16f), floatArrayOf(4f, 8f, 16f, 8f, 16f, 20f, 4f, 20f, 4f, 8f),
    floatArrayOf(10f, 11f, 10f, 17f), floatArrayOf(7f, 14f, 13f, 14f))

// A figure of eight on its side, in short steps.
private val infinity = Glyph(
    FloatArray(2 * 41).also { line ->
        for (k in 0..40) {
            val t = 2 * Math.PI * k / 40
            val d = 1 + sin(t) * sin(t)
            line[2 * k] = (12 + 9.5 * cos(t) / d).toFloat()
            line[2 * k + 1] = (12 + 9.5 * sin(t) * cos(t) / d).toFloat()
        }
    })

// The Buildings button of the play bar, and the Homes tab.
val Glyph.Companion.HOUSE: Glyph get() = house

// The tabs of the building catalogue.
val Glyph.Companion.SHOP: Glyph get() = shop
val Glyph.Companion.OFFICE: Glyph get() = office
val Glyph.Companion.FACTORY: Glyph get() = factory

// Move and Remove in the building catalogue.
val Glyph.Companion.MOVE: Glyph get() = move
val Glyph.Companion.TRASH: Glyph get() = trash

// A town with unlimited buildings, and the copy that makes one.
val Glyph.Companion.INFINITY: Glyph get() = infinity
val Glyph.Companion.COPY: Glyph get() = copy
