package com.playroadwright.inspection

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.inspection.InspectionDetail
import com.playroadwright.game.inspection.point
import com.playroadwright.game.map.Point
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.paint
import com.playroadwright.map.path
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
    private var drawn: InspectionDetail? = null
    // The lines of the last detail, made again only for a new one.
    private var shaped: InspectionDetail? = null
    private var route = Path()
    private var usual = Path()
    private val spokes = Path()
    private var places = emptyList<Point>()
    private var dash: DashPathEffect? = null
    private var dashPixel = 0f
    // Where the subject is at this frame.
    private val pose = VehiclePose()
    private val here = FloatArray(2)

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
        if (detail !== shaped) shape(detail)
        val building = detail.building
        if (building != null) {
            val other = if (building.residents) WORK else HOME
            stroke(canvas, spokes, MapArtwork.OUTLINE, maxOf(1.4f, 4 * pixel))
            stroke(canvas, spokes, other, maxOf(0.6f, 2 * pixel))
            for (point in places) ring(canvas, point, other, pixel)
            ring(canvas, building.point, if (building.residents) HOME else WORK, pixel)
            return
        }
        val shown = detail.frame
        val freight = inspection.inspector.freight
        if (freight.size >= 4 || shown.usual.size >= 4) {
            stroke(canvas, usual, MapArtwork.OUTLINE, maxOf(2.4f, 8 * pixel))
            if (dash == null || pixel != dashPixel) {
                dash = DashPathEffect(floatArrayOf(maxOf(3f, 10 * pixel), maxOf(2.2f, 7 * pixel)), 0f)
                dashPixel = pixel
            }
            line.pathEffect = dash
            stroke(canvas, usual, Color.WHITE, maxOf(1.2f, 4 * pixel))
            line.pathEffect = null
        }
        if (shown.route.size >= 4) {
            stroke(canvas, route, MapArtwork.OUTLINE, maxOf(2.2f, 7 * pixel))
            stroke(canvas, route, ROUTE, maxOf(1.2f, 4 * pixel))
        }
        if (freight.size >= 4) {
            ring(canvas, freight.point(0), WORK, pixel)
            ring(canvas, freight.point(freight.size - 2), DESTINATION, pixel)
        }
        val marks = shown.marks
        for (i in 0..marks.size - 3 step 3) {
            val kind = marks[i + 2]
            if (kind == 0f) continue
            ring(canvas, marks.point(i), when (kind) { 1f -> HOME; 2f -> WORK; else -> DESTINATION }, pixel)
        }
        if (detail.locate(status, blend, pose, here)) ring(canvas, here[0], here[1], Color.WHITE, pixel, small = true)
    }

    private fun shape(detail: InspectionDetail) {
        shaped = detail
        route = detail.frame.route.toFloatArray().path()
        // The freight behind a noise letter takes the place of the usual way.
        usual = inspection.inspector.freight.ifEmpty { detail.frame.usual }.toFloatArray().path()
        spokes.rewind()
        val building = detail.building
        places = building?.people?.mapNotNull { it.otherPoint }?.distinct() ?: emptyList()
        if (building == null) return
        val from = building.point
        for (point in places) {
            spokes.moveTo(from.x.toFloat(), from.y.toFloat())
            spokes.lineTo(point.x.toFloat(), point.y.toFloat())
        }
    }

    private fun stroke(canvas: Canvas, path: Path, colour: Int, width: Float) = canvas.drawPath(path, pen(colour, width))

    private fun pen(colour: Int, width: Float) = line.apply {
        color = colour
        strokeWidth = width
    }

    private fun ring(canvas: Canvas, point: Point, colour: Int, pixel: Float) =
        ring(canvas, point.x.toFloat(), point.y.toFloat(), colour, pixel)

    private fun ring(canvas: Canvas, x: Float, y: Float, colour: Int, pixel: Float, small: Boolean = false) {
        val radius = maxOf(if (small) 5f else 8.5f, 9 * pixel)
        canvas.drawCircle(x, y, radius, pen(MapArtwork.OUTLINE, maxOf(1.4f, 6 * pixel)))
        canvas.drawCircle(x, y, radius, pen(colour, maxOf(0.7f, 3 * pixel)))
    }

    private companion object {
        val HOME = paint(0x7dffb0)
        val WORK = paint(0x7db8ff)
        val DESTINATION = paint(0xffc857)
        val ROUTE = paint(0xffd43b)
    }
}
