package com.playroadwright.plans

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import androidx.core.graphics.withTranslation
import com.playroadwright.game.scenery.MapColours
import com.playroadwright.map.INK
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.paint
import uniffi.roadwright_native.AffectedBuilding
import uniffi.roadwright_native.BuildingEffect
import uniffi.roadwright_native.FinishedPlan

// The finished look of what an open tool would build. Each partner of a
// road tool keeps one. `show` it a plan, and `draw` lays it out once.
internal class PlanLayer {
    private val painter by lazy(LazyThreadSafetyMode.NONE) { PlanPainter() }
    private var plan: FinishedPlan? = null
    private var refused = false
    private var laid: PlanShapes? = null

    // `refused`: the tool does not build what Rust would build.
    fun show(plan: FinishedPlan?, refused: Boolean = false) {
        if (plan === this.plan && refused == this.refused) return
        this.plan = plan
        this.refused = refused
        laid = null
    }

    fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        val plan = plan ?: return
        val laid = laid ?: PlanShapes(plan, art.art, shapes.paths.snapshot.laneWidth, refused).also { laid = it }
        painter.draw(canvas, art, laid, zoom)
    }
}

// Paints a preview as finished work, with the canvas in metres. `zoom` is
// points for a metre, which keeps outlines and marks readable from afar.
internal class PlanPainter {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeJoin = Paint.Join.ROUND }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val box = RectF()

    fun draw(canvas: Canvas, art: MapArtwork, shapes: PlanShapes, zoom: Float) {
        coats(canvas, shapes.bridges, zoom)
        for (level in shapes.levels) {
            coats(canvas, level.roads, zoom)
            art.lines(canvas, level.markings, zoom, zoom * PIXELS)
            coats(canvas, level.arrows, zoom)
        }
        coats(canvas, shapes.lanes, zoom)
        for (building in shapes.plan.buildings) footprint(canvas, building, zoom)
        coats(canvas, shapes.turns, zoom)
        ruler(canvas, shapes.ruler, zoom)
        for (bar in shapes.bars) bar(canvas, bar, zoom)
        for (i in 0..shapes.marks.size - 4 step 4) mark(canvas, shapes.art.colours, shapes.marks, i, zoom)
    }

    private fun coats(canvas: Canvas, coats: List<PlanShapes.Coat>, zoom: Float) {
        val rim = maxOf(0.35f, 2.2f / zoom)
        for (i in coats.indices) {
            val coat = coats[i]
            val width = coat.width + coat.rims * rim + coat.points / zoom
            line.style = if (width > 0) Paint.Style.STROKE else Paint.Style.FILL
            line.strokeWidth = width
            line.strokeCap = coat.cap
            line.color = coat.colour
            canvas.drawPath(coat.path, line)
        }
        line.style = Paint.Style.STROKE
        line.strokeCap = Paint.Cap.ROUND
    }

    // Where a building will stand, or the one that is in the way.
    private fun footprint(canvas: Canvas, building: AffectedBuilding, zoom: Float) {
        val colour = building.colour.toInt()
        canvas.withTranslation(building.x, building.y) {
            rotate(Math.toDegrees(building.facing.toDouble()).toFloat())
            box.set(-building.depth / 2, -building.width / 2, building.depth / 2, building.width / 2)
            fill.color = paint(colour, 0.5f)
            drawRect(box, fill)
            line.color = paint(PlanShapes.mix(colour, INK, 0.45f))
            line.strokeWidth = 3 / zoom
            drawRect(box, line)
            if (building.effect == BuildingEffect.REMOVED) {
                // A cross, so that the colour is not the only sign.
                drawLine(box.left, box.top, box.right, box.bottom, line)
                drawLine(box.left, box.bottom, box.right, box.top, line)
            }
        }
    }

    // A tick each 10 metres along the edge, and a longer one each 50.
    private fun ruler(canvas: Canvas, ticks: FloatArray, zoom: Float) {
        line.color = RULER
        line.strokeWidth = 1.5f / zoom
        for (i in 0..ticks.size - 6 step 6) {
            val length = (if (ticks[i + 5] > 0) 10 else 5) / zoom
            canvas.drawLine(ticks[i], ticks[i + 1], ticks[i] + ticks[i + 2] * length, ticks[i + 1] + ticks[i + 3] * length, line)
        }
    }

    // As wide as the lane or the road, with a tick at each kerb.
    private fun bar(canvas: Canvas, bar: PlanShapes.Bar, zoom: Float) {
        val x = bar.x + bar.dx * bar.width
        val y = bar.y + bar.dy * bar.width
        val dx = -bar.dy * 5 / zoom
        val dy = bar.dx * 5 / zoom
        for (edge in 0..1) {
            line.color = if (edge == 0) MapArtwork.OUTLINE else bar.colour
            line.strokeWidth = (if (edge == 0) 5f else 2.5f) / zoom
            canvas.drawLine(bar.x, bar.y, x, y, line)
            canvas.drawLine(bar.x - dx, bar.y - dy, bar.x + dx, bar.y + dy, line)
            canvas.drawLine(x - dx, y - dy, x + dx, y + dy, line)
        }
    }

    private fun mark(canvas: Canvas, colours: MapColours, marks: FloatArray, i: Int, zoom: Float) {
        when (marks[i + 2].toInt()) {
            0 -> ring(canvas, marks[i], marks[i + 1], 5f, 0xffffff, zoom)
            1 -> ring(canvas, marks[i], marks[i + 1], 9f, colours.meets, zoom)
            2 -> disc(canvas, marks[i], marks[i + 1], 6f, colours.meets, zoom)
            3 -> disc(canvas, marks[i], marks[i + 1], 5f, 0xffffff, zoom)
            4 -> ring(canvas, marks[i], marks[i + 1], 12f, colours.refused, zoom)
            // A deck already shows a pass. Keep the marks for what connects.
        }
    }

    private fun ring(canvas: Canvas, x: Float, y: Float, radius: Float, colour: Int, zoom: Float) {
        line.color = MapArtwork.OUTLINE
        line.strokeWidth = 6 / zoom
        canvas.drawCircle(x, y, radius / zoom, line)
        line.color = paint(colour)
        line.strokeWidth = 3 / zoom
        canvas.drawCircle(x, y, radius / zoom, line)
    }

    private fun disc(canvas: Canvas, x: Float, y: Float, radius: Float, colour: Int, zoom: Float) {
        fill.color = paint(colour)
        canvas.drawCircle(x, y, radius / zoom, fill)
        line.color = MapArtwork.OUTLINE
        line.strokeWidth = 2.5f / zoom
        canvas.drawCircle(x, y, radius / zoom, line)
    }

    private companion object {
        // About how many pixels a phone has for a point.
        const val PIXELS = 3f
        val RULER = paint(INK, 0.85f)
    }
}
