package com.playroadwright

import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Shader
import androidx.core.graphics.withTranslation
import com.playroadwright.game.RoadArrow

// Paints the previews of the ramp, roundabout slips and layout tools, in
// metres: roads that would be built, dots and the arrows of one-way
// roads. The iOS map view draws these for every road tool.
internal class HighwayPainter {
    val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    // Only the arrows come from here, so it needs no building art.
    private val art = MapArtwork(LotArt { "[]" })

    // One road of a preview, made once for each preview, from level `from`
    // to level `to`, in `colour`. A ramp between levels blends from one
    // colour to the next. A one-way road has an arrow.
    class Ghost(
        val path: Path, val width: Float, val colour: Int, val from: Int, val to: Int,
        val ramp: LinearGradient?, val arrow: RoadArrow?,
    )

    fun ghost(points: List<Float>, width: Float, colour: Int, oneWay: Boolean, from: Int = 0, to: Int = 0): Ghost {
        val line = points.toFloatArray()
        val ramp = if (from == to || line.size < 4) null else LinearGradient(
            line[0], line[1], line[line.size - 2], line[line.size - 1],
            MapArtwork.deck(from, colour), MapArtwork.deck(to, colour), Shader.TileMode.CLAMP)
        return Ghost(line.path(), width, colour, from, to, ramp, if (oneWay) RoadArrow.of(line) else null)
    }

    fun draw(canvas: Canvas, ghost: Ghost, zoom: Float) {
        val colour = ghost.colour
        val level = maxOf(ghost.from, ghost.to)
        if (level > 0) {
            val offset = level * 2.5f
            canvas.withTranslation(offset, offset) { stroke(this, ghost.path, SHADOW, ghost.width + 4) }
        }
        stroke(canvas, ghost.path, MapArtwork.OUTLINE, ghost.width + 4)
        if (ghost.ramp == null) {
            stroke(canvas, ghost.path, MapArtwork.deck(ghost.to, colour), ghost.width)
        } else {
            line.shader = ghost.ramp
            stroke(canvas, ghost.path, colour, ghost.width)
            line.shader = null
        }
        ghost.arrow?.let { arrow(canvas, it, zoom) }
    }

    fun arrow(canvas: Canvas, arrow: RoadArrow, zoom: Float) = art.direction(canvas, arrow, zoom)

    fun dot(canvas: Canvas, x: Float, y: Float, colour: Int, zoom: Float) {
        val r = 9 / zoom
        fill.color = colour
        canvas.drawCircle(x, y, r, fill)
        line.color = MapArtwork.OUTLINE
        line.strokeWidth = 2 / zoom
        canvas.drawCircle(x, y, r, line)
        fill.color = MapArtwork.OUTLINE
        canvas.drawCircle(x, y, r * 0.27f, fill)
    }

    fun stroke(canvas: Canvas, path: Path, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawPath(path, line)
    }

    companion object {
        val GREEN = paint(0x44dbad)
        val YELLOW = paint(0xffd84d)
        val RED = paint(0xde4946)
        private val SHADOW = paint(0x242441, 0.3f)
    }
}
