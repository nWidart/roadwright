package com.playroadwright.land

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import androidx.core.graphics.withTranslation
import com.playroadwright.game.land.LandScouting
import com.playroadwright.map.INK
import com.playroadwright.map.paint
import uniffi.roadwright_native.LandSite

// A place where a building fits, on the map: a yellow dot, the street it
// needs in white, and its name below. The web draws it so in
// app/src/progress/tiles.ts. `fontScale` is that of the bars. Use it from
// the main thread. The map draws this at every frame of the traffic, so
// `changed` keeps what the label needs.
class LandSiteMarks(private val land: LandScouting, fontScale: Float) {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val words = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.DEFAULT_BOLD
        textAlign = Paint.Align.CENTER
        color = Color.WHITE
        isSubpixelText = true
        textSize = 12 * fontScale
    }
    private val step = words.fontSpacing
    private val rise = -words.fontMetrics.ascent
    private var drawn: LandSite? = null
    // The label of `drawn`, and half its width in points.
    private var lines = emptyList<String>()
    private var half = 0f

    // Whether the site changed since the last call, so it must be drawn
    // again. Call it before `draw`.
    fun changed(): Boolean {
        val site = land.site
        if (site === drawn) return false
        drawn = site
        lines = site?.label?.split(" · ").orEmpty()
        half = (lines.maxOfOrNull(words::measureText) ?: 0f) / 2 + 8
        return true
    }

    // Draw in metres. `zoom` is in points a metre.
    fun draw(canvas: Canvas, zoom: Double) {
        val site = drawn ?: return
        val pixel = (1 / zoom).toFloat()
        val street = site.street
        if (street.size == 4) {
            // An edge keeps the white line in sight on light ground.
            street(canvas, street, OUTLINE, maxOf(6 + 3 * pixel, 7 * pixel))
            street(canvas, street, Color.WHITE, maxOf(6f, 4 * pixel))
        }
        val radius = maxOf(10f, 7 * pixel)
        fill.color = SITE
        canvas.drawCircle(site.x, site.y, radius, fill)
        line.color = OUTLINE
        line.strokeWidth = maxOf(2f, 1.5f * pixel)
        canvas.drawCircle(site.x, site.y, radius, line)
        canvas.withTranslation(site.x, site.y + radius + 8 * pixel) {
            scale(pixel, pixel)
            name(this)
        }
    }

    private fun street(canvas: Canvas, street: List<Float>, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawLine(street[0], street[1], street[2], street[3], line)
    }

    // The label on ink, a line for the building and one for its street,
    // from the middle of its top. It draws in points.
    private fun name(canvas: Canvas) {
        fill.color = OUTLINE
        canvas.drawRoundRect(-half, 0f, half, lines.size * step + 8, 8f, 8f, fill)
        for (i in lines.indices) canvas.drawText(lines[i], 0f, 4 + i * step + rise, words)
    }

    private companion object {
        val OUTLINE = paint(INK)
        val SITE = paint(0xffce25)
    }
}
