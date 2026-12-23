package com.playroadwright.layouts

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import com.playroadwright.game.RoadArrow
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.paint
import com.playroadwright.map.path
import com.playroadwright.plans.PlanLayer
import com.playroadwright.roads.highways.HighwayPainter
import uniffi.roadwright_native.LayoutPreview
import uniffi.roadwright_native.LayoutRoad

// The preview of a layout or of a parallel road, as finished work, with a
// cross where it cannot be built.
internal class PlannedLayout {
    private val planned = PlanLayer()
    private val map = LayoutMap()
    var preview: LayoutPreview? = null
        private set
    // The flat look, for a preview with no finished one.
    private var shapes: LayoutMap.Shapes? = null

    fun show(draft: LayoutPreview?) {
        if (draft !== preview) shapes = draft?.takeIf { it.finished == null }?.let(LayoutMap::Shapes)
        preview = draft
        planned.show(draft?.finished)
    }

    fun draw(canvas: Canvas, map: MapShapes, art: MapArtwork, zoom: Float) {
        val draft = preview ?: return
        val flat = shapes
        if (flat != null) return this.map.draw(canvas, art, draft, flat, zoom)
        planned.draw(canvas, map, art, zoom)
        this.map.conflicts(canvas, draft.conflicts, zoom, large = true)
    }
}

// Draws a layout in metres: the ring of a roundabout, the roads of an
// interchange or the stripes of new turn lanes, with dots where roads
// join. Green can be built, red cannot. Ported from the iOS LayoutMap.
internal class LayoutMap {
    private val painter = HighwayPainter()
    private val line = painter.line
    private val fill = painter.fill
    private val cross = Path()

    // Layout roads, made once: their paths, the arrows of one-way roads
    // and the roads of each deck, ground first.
    class Roads(roads: List<LayoutRoad>) {
        private val lines = roads.map { it.points.toFloatArray() }
        val paths = lines.map { it.path() }
        val widths = roads.map { it.width }
        val arrows = roads.indices.map { if (roads[it].oneWay) RoadArrow.of(lines[it]) else null }
        val decks = listOf(false, true).map { raised -> roads.indices.filter { roads[it].raised == raised } }
        // The box around every road. Its left passes its right when there
        // is no road.
        val bounds = RectF(Float.MAX_VALUE, Float.MAX_VALUE, -Float.MAX_VALUE, -Float.MAX_VALUE).apply {
            for (line in lines) {
                for (i in 0 until line.size - 1 step 2) {
                    left = minOf(left, line[i])
                    right = maxOf(right, line[i])
                    top = minOf(top, line[i + 1])
                    bottom = maxOf(bottom, line[i + 1])
                }
            }
        }
    }

    // One preview's roads and turn lanes, made once for each preview.
    class Shapes(draft: LayoutPreview) {
        val roads = Roads(draft.roads)
        private val lines = draft.lanes.map { it.toFloatArray() }
        val lanes = lines.map { it.path() }
        val laneArrows = lines.map { RoadArrow.of(it) }
    }

    fun draw(canvas: Canvas, art: MapArtwork, draft: LayoutPreview, shapes: Shapes, zoom: Float) {
        val colour = if (draft.allowed) HighwayPainter.GREEN else RED
        val ring = draft.ring
        if (ring != null) {
            val width = maxOf(2 / zoom, ring.width)
            stroke(colour = MapArtwork.OUTLINE, width = width + 2.5f / zoom)
            canvas.drawCircle(ring.x, ring.y, ring.radius, line)
            stroke(colour = colour, width = width)
            canvas.drawCircle(ring.x, ring.y, ring.radius, line)
        } else {
            ramps(
                canvas, shapes.roads, zoom, if (draft.conflicts.isEmpty()) colour else BLUE,
                draft.conflicts, art = art)
            for ((i, lane) in shapes.lanes.withIndex()) {
                for (outline in listOf(true, false)) {
                    stroke(
                        if (outline) MapArtwork.OUTLINE else HighwayPainter.YELLOW,
                        maxOf(2f, 2 / zoom) + if (outline) 1.5f / zoom else 0f)
                    canvas.drawPath(lane, line)
                }
                shapes.laneArrows[i]?.let { art.direction(canvas, it, zoom) }
            }
        }
        val meets = ring?.meets ?: draft.meets
        line.strokeWidth = 2 / zoom
        line.color = MapArtwork.OUTLINE
        fill.color = if (draft.allowed) HighwayPainter.YELLOW else Color.WHITE
        for (i in 0 until meets.size - 1 step 2) {
            canvas.drawCircle(meets[i], meets[i + 1], 5 / zoom, fill)
            canvas.drawCircle(meets[i], meets[i + 1], 5 / zoom, line)
        }
    }

    // Draw the upper deck last, including its outline. The catalogue and
    // the full-size preview use the same drawing. `colour` paints every
    // road; without it each deck has its own. With the map `art`, one-way
    // roads show their arrows and conflicts show as a large red cross.
    fun ramps(
        canvas: Canvas, roads: Roads, zoom: Float, colour: Int? = null,
        conflicts: List<Float> = emptyList(), art: MapArtwork? = null,
    ) {
        val blocked = (2 until conflicts.size step 3).map { conflicts[it].toInt() }.toSet()
        for ((deck, layer) in roads.decks.withIndex()) {
            val surface = colour ?: if (deck == 1) RAISED else GROUND
            for (outline in listOf(true, false)) {
                for (index in layer) {
                    val width = maxOf(roads.widths[index], 1.6f / zoom)
                    stroke(
                        if (outline) MapArtwork.OUTLINE else if (index in blocked) RED else surface,
                        width + if (outline) 2 / zoom else 0f)
                    canvas.drawPath(roads.paths[index], line)
                }
            }
            if (art != null) {
                for (index in layer) roads.arrows[index]?.let { art.direction(canvas, it, zoom) }
            }
        }
        conflicts(canvas, conflicts, zoom, large = art != null)
    }

    // Where a layout cannot be built.
    fun conflicts(canvas: Canvas, conflicts: List<Float>, zoom: Float, large: Boolean) {
        for (i in 0 until conflicts.size - 2 step 3) {
            val x = conflicts[i]
            val y = conflicts[i + 1]
            val radius = (if (large) 7 else 3) / zoom
            fill.color = RED
            canvas.drawCircle(x, y, radius, fill)
            stroke(MapArtwork.OUTLINE, 1.5f / zoom)
            canvas.drawCircle(x, y, radius, line)
            if (large) {
                val r = 3 / zoom
                cross.rewind()
                cross.moveTo(x - r, y + r)
                cross.lineTo(x + r, y - r)
                cross.moveTo(x - r, y - r)
                cross.lineTo(x + r, y + r)
                stroke(Color.WHITE, 2 / zoom)
                canvas.drawPath(cross, line)
            }
        }
    }

    private fun stroke(colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
    }

    companion object {
        private val RED = paint(0xf24b44)
        private val BLUE = paint(0x9fc8df)
        private val RAISED = paint(0x85d7ff)
        private val GROUND = paint(0xffe9a8)
        // Interchanges in the catalogue and beside the hint, in one colour.
        val OVERVIEW = BLUE
    }
}
