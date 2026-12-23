package com.playroadwright.roads.highways

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.paint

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
    }
}
