package com.playroadwright.progression

import com.playroadwright.shared.Glyph
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

// The glyphs of the level button, the banners and the progress sheets.
internal object ProgressGlyphs {
    val STAR = Glyph(star())
    val FORWARD = Glyph(floatArrayOf(9f, 5f, 16f, 12f, 9f, 19f))
    val SCOPE = Glyph(
        circle(12f, 12f, 7f),
        floatArrayOf(12f, 2f, 12f, 7f), floatArrayOf(12f, 17f, 12f, 22f),
        floatArrayOf(2f, 12f, 7f, 12f), floatArrayOf(17f, 12f, 22f, 12f))
    val RING = Glyph(circle(12f, 12f, 8.5f))
    val DONE = Glyph(circle(12f, 12f, 8.5f), floatArrayOf(8f, 12.5f, 11f, 15.5f, 16.5f, 9f))
    val LOCK = Glyph(
        floatArrayOf(6f, 11f, 18f, 11f, 18f, 20f, 6f, 20f, 6f, 11f),
        floatArrayOf(8.5f, 11f, 8.5f, 8f, 10f, 5f, 14f, 5f, 15.5f, 8f, 15.5f, 11f))
    val PLUS = Glyph(floatArrayOf(12f, 6f, 12f, 18f), floatArrayOf(6f, 12f, 18f, 12f))
    val MINUS = Glyph(floatArrayOf(6f, 12f, 18f, 12f))
    val ARROW = Glyph(floatArrayOf(5f, 12f, 19f, 12f), floatArrayOf(13f, 6f, 19f, 12f, 13f, 18f))
    val WARNING = Glyph(
        floatArrayOf(12f, 4f, 21f, 20f, 3f, 20f, 12f, 4f),
        floatArrayOf(12f, 10f, 12f, 14f), floatArrayOf(12f, 17f, 12f, 17.2f))
    val CAR = Glyph(
        floatArrayOf(4f, 17f, 4f, 11f, 7f, 11f, 9f, 7f, 15f, 7f, 17f, 11f, 20f, 11f, 20f, 17f, 4f, 17f),
        floatArrayOf(7f, 17f, 7f, 19f), floatArrayOf(17f, 17f, 17f, 19f))
    val FLAG = Glyph(floatArrayOf(6f, 21f, 6f, 4f, 18f, 4f, 15f, 8f, 18f, 12f, 6f, 12f))
    val TILES = Glyph(
        floatArrayOf(4f, 4f, 20f, 4f, 20f, 20f, 4f, 20f, 4f, 4f),
        floatArrayOf(9.3f, 4f, 9.3f, 20f), floatArrayOf(14.7f, 4f, 14.7f, 20f),
        floatArrayOf(4f, 9.3f, 20f, 9.3f), floatArrayOf(4f, 14.7f, 20f, 14.7f))
    val CHART = Glyph(
        floatArrayOf(4f, 20f, 20f, 20f), floatArrayOf(7f, 17f, 7f, 13f),
        floatArrayOf(12f, 17f, 12f, 5f), floatArrayOf(17f, 17f, 17f, 9f))
    val LEDGER = Glyph(
        floatArrayOf(4f, 5f, 20f, 5f, 20f, 19f, 4f, 19f, 4f, 5f),
        floatArrayOf(8f, 9.5f, 16f, 9.5f), floatArrayOf(8f, 14.5f, 16f, 14.5f))

    private fun circle(x: Float, y: Float, r: Float): FloatArray {
        val points = FloatArray(2 * 25)
        for (k in 0..24) {
            val angle = 2 * PI * k / 24
            points[2 * k] = x + r * cos(angle).toFloat()
            points[2 * k + 1] = y + r * sin(angle).toFloat()
        }
        return points
    }

    // Five points, the top one up.
    private fun star(): FloatArray {
        val points = FloatArray(2 * 11)
        for (k in 0..10) {
            val angle = PI * k / 5 - PI / 2
            val r = if (k % 2 == 0) 9.5f else 4f
            points[2 * k] = 12f + r * cos(angle).toFloat()
            points[2 * k + 1] = 12.8f + r * sin(angle).toFloat()
        }
        return points
    }
}
