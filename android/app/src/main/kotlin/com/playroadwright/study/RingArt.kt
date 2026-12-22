package com.playroadwright.study

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import androidx.compose.ui.graphics.toArgb
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.paint
import com.playroadwright.paper
import kotlin.math.roundToInt
import uniffi.roadwright_native.LostTimeRing

// The rings around the worst junctions, which fill as more time is lost
// there. The number says which is worst, so the colour never says it
// alone. All sizes are in points of the screen but the way round the
// junction. The map draws these at every frame of the traffic, so nothing
// here makes an object.
internal class RingArt {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val number = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = PAPER
        textSize = 11f
        typeface = Typeface.DEFAULT_BOLD
        textAlign = Paint.Align.CENTER
    }
    private val rise = -(number.ascent() + number.descent()) / 2
    private val box = RectF()

    // The rings on one level, in metres.
    fun draw(canvas: Canvas, rings: List<LostTimeRing>, level: Int, zoom: Float) {
        for (i in rings.indices) {
            if (rings[i].level.roundToInt() == level) draw(canvas, rings[i], zoom)
        }
    }

    private fun draw(canvas: Canvas, ring: LostTimeRing, zoom: Float) {
        val r = radius(zoom)
        circle(canvas, ring, r, INK, (BAND + 2 * EDGE) / zoom)
        circle(canvas, ring, r, PAPER, BAND / zoom)
        // Clockwise from the top, as a clock fills.
        line.color = paint(ring.colour.toInt())
        box.set(ring.x - r, ring.y - r, ring.x + r, ring.y + r)
        canvas.drawArc(box, -90f, 360 * ring.share, false, line)
        canvas.save()
        canvas.translate(ring.x + r * CORNER, ring.y - r * CORNER)
        canvas.scale(1 / zoom, 1 / zoom)
        fill.color = INK
        canvas.drawCircle(0f, 0f, BADGE, fill)
        line.color = PAPER
        line.strokeWidth = EDGE
        canvas.drawCircle(0f, 0f, BADGE, line)
        canvas.drawText(RANKS[ring.rank.toInt().coerceIn(RANKS.indices)], 0f, rise, number)
        canvas.restore()
    }

    private fun circle(canvas: Canvas, ring: LostTimeRing, r: Float, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawCircle(ring.x, ring.y, r, line)
    }

    companion object {
        private val INK = MapArtwork.OUTLINE
        private val PAPER = paper.toArgb()
        private const val BAND = 5f
        private const val EDGE = 1.5f
        private const val BADGE = 8f
        // Half the square root of two: up and to the right on the ring.
        private const val CORNER = 0.70710677f
        private val RANKS = arrayOf("0", "1", "2", "3", "4", "5", "6", "7", "8", "9")

        // How far the ring is from the middle, in metres. It reads at every
        // zoom, and close up it goes round the junction.
        fun radius(zoom: Float): Float = maxOf(13 / zoom, 13f)
    }
}
