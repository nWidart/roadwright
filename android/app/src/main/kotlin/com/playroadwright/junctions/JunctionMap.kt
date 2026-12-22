package com.playroadwright.junctions

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import androidx.core.graphics.withTranslation
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.junctions.JunctionControl
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.paint
import com.playroadwright.map.path
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

// Draws the signs and the signal lamps at junctions. Rust sends kind, x,
// y, angle, elevation and lane for every sign or lamp. Use one of these
// from one thread only.
class JunctionMap(lots: LotArt) {
    // The web's own give-way sign.
    private val giveWay by lazy(LazyThreadSafetyMode.NONE) { lots.map.signs.giveWay.map { it to it.shapes.path() } }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    // Its corners are sharp, as on the web.
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val clip = Rect()

    fun controls(values: FloatArray, canvas: Canvas, zoom: Float) {
        if (zoom < 0.85f || values.isEmpty() || !canvas.getClipBounds(clip)) return
        clip.inset(-10, -10)
        for (i in values.indices step JunctionControl.STRIDE) {
            val kind = values[i].toInt()
            val x = values[i + 1]
            val y = values[i + 2]
            if (kind > 7 || x < clip.left || x > clip.right || y < clip.top || y > clip.bottom) continue
            canvas.withTranslation(x, y) {
                val size = if (kind < 4) maxOf(2.4f / zoom, 1.15f) else maxOf(4.5f / zoom, 2.4f)
                scale(size, size)
                line.strokeWidth = 0.26f
                line.color = MapArtwork.OUTLINE
                // These turn with their traffic, and the bus lane sign does not.
                if (kind in 4..6) rotate(Math.toDegrees(values[i + 3].toDouble()).toFloat())
                when {
                    kind == 7 -> busLane(this)
                    kind == 4 -> for ((coat, path) in giveWay) {
                        val brush = if (coat.stroke == null) fill else line
                        brush.color = paint(coat.fill ?: coat.stroke!!, coat.alpha)
                        line.strokeWidth = coat.width
                        drawPath(path, brush)
                    }
                    kind < 4 -> {
                        fill.color = if (kind == 0) RED else if (kind == 1) ORANGE else GREEN
                        drawCircle(0f, 0f, 1f, fill)
                        drawCircle(0f, 0f, 1f, line)
                        if (kind == 3) {
                            fill.color = Color.WHITE
                            drawCircle(0f, 0f, 0.44f, fill)
                        }
                    }
                    else -> {
                        // Stop has eight sides and priority is a diamond.
                        val polygon = if (kind == 5) OCTAGON else DIAMOND
                        fill.color = if (kind == 6) YELLOW else RED
                        drawPath(polygon, fill)
                        drawPath(polygon, line)
                        scale(0.55f, 0.55f)
                        line.color = Color.WHITE
                        drawPath(polygon, line)
                    }
                }
            }
        }
    }

    // The round blue sign with a white bus at the start of a bus lane.
    private fun busLane(canvas: Canvas) {
        fill.color = BLUE
        line.color = Color.WHITE
        line.strokeWidth = 0.16f
        canvas.drawCircle(0f, 0f, 1f, fill)
        canvas.drawCircle(0f, 0f, 1f, line)
        fill.color = Color.WHITE
        canvas.drawRect(-0.5f, -0.61f, 0.5f, 0.47f, fill)
        canvas.drawRect(-0.4f, 0.45f, -0.21f, 0.63f, fill)
        canvas.drawRect(0.21f, 0.45f, 0.4f, 0.63f, fill)
        fill.color = BLUE
        canvas.drawRect(-0.37f, -0.45f, 0.37f, 0f, fill)
    }

    companion object {
        val BLUE = paint(0x2353a0)
        // The system colours that iOS paints these with.
        private val RED = paint(0xff3b30)
        private val ORANGE = paint(0xff9500)
        private val GREEN = paint(0x34c759)
        val YELLOW = paint(0xffcc00)
        private val OCTAGON = polygon(8, PI / 8)
        private val DIAMOND = polygon(4, 0.0)

        private fun polygon(sides: Int, offset: Double) = Path().apply {
            for (index in 0 until sides) {
                val a = offset + index * 2 * PI / sides
                val x = cos(a).toFloat()
                val y = sin(a).toFloat()
                if (index == 0) moveTo(x, y) else lineTo(x, y)
            }
            close()
        }
    }
}
