package com.playroadwright

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import com.playroadwright.game.Inspection
import com.playroadwright.game.InspectionDetail
import com.playroadwright.game.Point
import com.playroadwright.game.point
import uniffi.roadwright_native.InspectionFrame
import uniffi.roadwright_native.Status

// What the map shows of the thing under inspection, over the traffic: the
// route, the usual way to work, rings at home, work and where it is now.
// A building shows lines to where its people work or live. Use it from
// the main thread.
class InspectionMarks(private val inspection: Inspection) {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val ring = Path()
    private val spoke = Path()
    private var drawn: InspectionDetail? = null
    // The lines of the last frame, made again only for a new one.
    private var frame: InspectionFrame? = null
    private var route = Path()
    private var usual = Path()

    // Whether the inspection changed since the last call, so the traffic
    // must be drawn again.
    fun changed(): Boolean {
        val detail = inspection.inspector.detail
        if (detail === drawn) return false
        drawn = detail
        return true
    }

    // Draw in metres. `blend` is how far the town is into its step.
    fun draw(canvas: Canvas, status: Status, zoom: Double, blend: Float) {
        val detail = inspection.inspector.detail ?: return
        val pixel = (1 / zoom).toFloat()
        val building = detail.building
        if (building != null) {
            val other = if (building.residents) WORK else HOME
            val places = building.people.mapNotNull { it.otherPoint }.distinct()
            for (point in places) {
                spoke.rewind()
                spoke.moveTo(building.point.x.toFloat(), building.point.y.toFloat())
                spoke.lineTo(point.x.toFloat(), point.y.toFloat())
                stroke(canvas, spoke, INK, maxOf(1.4f, 4 * pixel))
                stroke(canvas, spoke, other, maxOf(0.6f, 2 * pixel))
            }
            for (point in places) ring(canvas, point, other, pixel)
            ring(canvas, building.point, if (building.residents) HOME else WORK, pixel)
            return
        }
        val shown = detail.frame
        if (shown !== frame) {
            frame = shown
            route = shown.route.toFloatArray().path()
            usual = shown.usual.toFloatArray().path()
        }
        if (shown.usual.size >= 4) {
            stroke(canvas, usual, INK, maxOf(2.4f, 8 * pixel))
            line.pathEffect = DashPathEffect(floatArrayOf(maxOf(3f, 10 * pixel), maxOf(2.2f, 7 * pixel)), 0f)
            stroke(canvas, usual, Color.WHITE, maxOf(1.2f, 4 * pixel))
            line.pathEffect = null
        }
        if (shown.route.size >= 4) {
            stroke(canvas, route, INK, maxOf(2.2f, 7 * pixel))
            stroke(canvas, route, ROUTE, maxOf(1.2f, 4 * pixel))
        }
        val marks = shown.marks
        for (i in 0..marks.size - 3 step 3) {
            val kind = marks[i + 2]
            if (kind == 0f) continue
            ring(canvas, marks.point(i), if (kind == 1f) HOME else if (kind == 2f) WORK else DESTINATION, pixel)
        }
        detail.position(status, blend)?.let { ring(canvas, it, Color.WHITE, pixel, here = true) }
    }

    private fun stroke(canvas: Canvas, path: Path, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawPath(path, line)
    }

    private fun ring(canvas: Canvas, point: Point, colour: Int, pixel: Float, here: Boolean = false) {
        val radius = maxOf(if (here) 5f else 8.5f, 9 * pixel)
        ring.rewind()
        ring.addCircle(point.x.toFloat(), point.y.toFloat(), radius, Path.Direction.CW)
        stroke(canvas, ring, INK, maxOf(1.4f, 6 * pixel))
        stroke(canvas, ring, colour, maxOf(0.7f, 3 * pixel))
    }

    private companion object {
        val INK = paint(0x2b3350)
        val HOME = paint(0x7dffb0)
        val WORK = paint(0x7db8ff)
        val DESTINATION = paint(0xffc857)
        val ROUTE = paint(0xffd43b)
    }
}
