package com.playroadwright.progression

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import com.playroadwright.game.progression.StreetSketch
import uniffi.roadwright_native.SuggestedStreet

// The sketch of a first street on the map: a dashed line with a circle at
// each end, as `previewStreet` in the web's app/src/progress/city.ts draws
// it. Use it from the main thread.
class StreetSketchMarks(private val sketch: StreetSketch) {
    private val dashes = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 7f
        color = Color.argb(204, 0x17, 0x43, 0x54)
        pathEffect = DashPathEffect(floatArrayOf(12f, 8f), 0f)
    }
    private val white = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }
    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 3f
        color = Color.rgb(0x17, 0x43, 0x54)
    }
    private var drawn: SuggestedStreet? = null

    // Whether the sketch changed since the last call, so it must be drawn
    // again.
    fun changed(): Boolean {
        val street = sketch.street
        if (street === drawn) return false
        drawn = street
        return true
    }

    // Draw in metres.
    fun draw(canvas: Canvas) {
        val street = sketch.street ?: return
        canvas.drawLine(street.fromX, street.fromY, street.toX, street.toY, dashes)
        for ((x, y) in listOf(street.fromX to street.fromY, street.toX to street.toY)) {
            canvas.drawCircle(x, y, 9f, white)
            canvas.drawCircle(x, y, 9f, ring)
        }
    }
}
