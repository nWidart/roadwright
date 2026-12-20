package com.playroadwright

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import androidx.core.graphics.withTranslation
import com.playroadwright.game.BusLine
import com.playroadwright.game.BusPlan
import com.playroadwright.game.Point
import com.playroadwright.game.Transit

// The colours a line can take, with their names. Ported from the iOS BusMap.
internal val transitColours = listOf(0x006e67, 0x255cc4, 0xb64a0c, 0x7741b5, 0xb9275b, 0x39732e, 0x454398, 0x895237)
internal val transitColourNames = listOf("Teal", "Blue", "Orange", "Violet", "Rose", "Green", "Indigo", "Brown")

// A line without a colour of its own takes one by its number.
internal val BusLine.tint: Int get() = (colour ?: (id.toInt() - 1)).mod(transitColours.size)
internal val BusLine.paintColour: Int get() = paint(transitColours[tint])

// Draws the lines, the stops and the draft over the map, in metres. The
// selected line, or the draft, shows above the others with its stops
// numbered and, while drawing, how far people walk to each stop.
internal class BusMap {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val label = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = android.graphics.Color.WHITE
        textSize = 12f
        typeface = Typeface.DEFAULT_BOLD
        textAlign = Paint.Align.CENTER
    }
    private var transit = Transit()
    // The routes as paths, made again only when Rust sends new ones.
    private var lineSource: Map<UInt, List<List<Point>>>? = null
    private var linePaths = emptyMap<UInt, Path>()
    private var planSource: BusPlan? = null
    private var planPath: Path? = null

    fun read(next: Transit) {
        transit = next
        if (next.paths !== lineSource) {
            lineSource = next.paths
            linePaths = next.paths.mapValues { (_, legs) -> route(legs) }
        }
        if (next.plan !== planSource) {
            planSource = next.plan
            planPath = next.plan?.let { route(it.paths) }
        }
    }

    private fun route(legs: List<List<Point>>) = Path().apply {
        for (leg in legs) {
            val first = leg.firstOrNull() ?: continue
            moveTo(first.x.toFloat(), first.y.toFloat())
            for (point in leg.drop(1)) lineTo(point.x.toFloat(), point.y.toFloat())
        }
    }

    fun draw(canvas: Canvas, zoom: Float) {
        val state = transit
        val draft = state.draft
        val selected = draft?.id ?: state.focus
        val route = draft?.stops ?: selected?.let { state.line(it)?.stops }.orEmpty()
        val accent = selected?.let { state.line(it)?.paintColour } ?: paint(transitColours[0])
        for (other in state.lines) {
            if (other.id == selected) continue
            val opacity = if (selected == null && !other.paused) 0.8f else 0.28f
            linePaths[other.id]?.let { trace(canvas, it, withAlpha(other.paintColour, opacity), 3f, zoom) }
        }
        if (selected != null) {
            val legs = if (draft == null) linePaths[selected] else planPath
            legs?.let {
                trace(canvas, it, android.graphics.Color.WHITE, 6f, zoom)
                trace(canvas, it, accent, 4f, zoom)
            }
        }
        if (draft != null) {
            val reach = (state.plan?.reach ?: 100.0).toFloat()
            for (p in route) circle(canvas, p, reach * zoom, withAlpha(accent, 0.08f), withAlpha(accent, 0.45f), 1f, zoom)
        }
        for (stop in state.stops) {
            if (stop.pos !in route) circle(canvas, stop.pos, 6f, android.graphics.Color.WHITE, STOP_EDGE, 2.5f, zoom)
        }
        for ((index, point) in route.withIndex()) {
            circle(canvas, point, 11f, accent, android.graphics.Color.WHITE, 2f, zoom)
            canvas.withTranslation(point.x.toFloat(), point.y.toFloat()) {
                scale(1 / zoom, 1 / zoom)
                drawText("${index + 1}", 0f, -(label.ascent() + label.descent()) / 2, label)
            }
        }
    }

    private fun trace(canvas: Canvas, path: Path, colour: Int, width: Float, zoom: Float) {
        line.color = colour
        line.strokeWidth = width / zoom
        canvas.drawPath(path, line)
    }

    private fun circle(canvas: Canvas, at: Point, radius: Float, inside: Int, edge: Int, width: Float, zoom: Float) {
        val r = radius / zoom
        val x = at.x.toFloat()
        val y = at.y.toFloat()
        fill.color = inside
        canvas.drawCircle(x, y, r, fill)
        line.color = edge
        line.strokeWidth = width / zoom
        canvas.drawCircle(x, y, r, line)
    }

    private fun withAlpha(colour: Int, alpha: Float) = (colour and 0xFFFFFF) or ((alpha * 255).toInt() shl 24)

    private companion object {
        val STOP_EDGE = paint(0x2b3350)
    }
}
