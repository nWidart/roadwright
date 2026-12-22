package com.playroadwright.land

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import com.playroadwright.game.land.LandScouting
import com.playroadwright.map.INK
import com.playroadwright.map.paint
import uniffi.roadwright_native.LandSite

// A place where a building fits, on the map: a yellow dot, the street it
// needs in white, and its name below. The web draws it so in
// app/src/progress/tiles.ts. `fontScale` is that of the bars. Use it from
// the main thread.
class LandSiteMarks(private val land: LandScouting, private val fontScale: Float) {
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
    }
    private var drawn: LandSite? = null

    // Whether the site changed since the last call, so it must be drawn
    // again.
    fun changed(): Boolean {
        val site = land.site
        if (site === drawn) return false
        drawn = site
        return true
    }

    // Draw in metres. `zoom` is in points a metre.
    fun draw(canvas: Canvas, zoom: Double) {
        val site = land.site ?: return
        val pixel = (1 / zoom).toFloat()
        val street = site.street
        if (street.size == 4) {
            // An edge keeps the white line in sight on light ground.
            for ((colour, width) in listOf(OUTLINE to 6 + 3 * pixel, Color.WHITE to 6f)) {
                line.color = colour
                line.strokeWidth = maxOf(width, if (colour == OUTLINE) 7 * pixel else 4 * pixel)
                canvas.drawLine(street[0], street[1], street[2], street[3], line)
            }
        }
        val radius = maxOf(10f, 7 * pixel)
        fill.color = SITE
        canvas.drawCircle(site.x, site.y, radius, fill)
        line.color = OUTLINE
        line.strokeWidth = maxOf(2f, 1.5f * pixel)
        canvas.drawCircle(site.x, site.y, radius, line)
        name(canvas, site, site.y + radius + 8 * pixel, pixel)
    }

    // The label on ink, a line for the building and one for its street.
    private fun name(canvas: Canvas, site: LandSite, top: Float, pixel: Float) {
        val lines = site.label.split(" · ")
        words.textSize = 12 * fontScale * pixel
        val step = words.fontSpacing
        val half = lines.maxOf(words::measureText) / 2 + 8 * pixel
        val corner = 8 * pixel
        fill.color = OUTLINE
        canvas.drawRoundRect(
            site.x - half, top, site.x + half, top + lines.size * step + 8 * pixel, corner, corner, fill)
        for ((i, text) in lines.withIndex()) {
            canvas.drawText(text, site.x, top + 4 * pixel + i * step - words.fontMetrics.ascent, words)
        }
    }

    private companion object {
        val OUTLINE = paint(INK)
        val SITE = paint(0xffce25)
    }
}
