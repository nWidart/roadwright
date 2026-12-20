package com.playroadwright

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import com.playroadwright.game.RoadArrow
import uniffi.roadwright_native.LayoutPreview
import uniffi.roadwright_native.LayoutRoad

// Draws a layout in metres: the ring of a roundabout, the roads of an
// interchange or the stripes of new turn lanes, with dots where roads
// join. Green can be built, red cannot. Ported from the iOS LayoutMap.
internal class LayoutMap {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val art = MapArtwork(LotArt { "[]" })
    private val cross = Path()

    // One preview's paths, made once for each preview.
    class Shapes(val roads: List<Path>, val lanes: List<Path>)

    fun shapes(draft: LayoutPreview) = Shapes(
        draft.roads.map { it.points.toFloatArray().path() }, draft.lanes.map { it.toFloatArray().path() })

    fun draw(canvas: Canvas, draft: LayoutPreview, shapes: Shapes, zoom: Float) {
        val colour = if (draft.allowed) GREEN else RED
        val ring = draft.ring
        if (ring != null) {
            val width = maxOf(2 / zoom, ring.width)
            stroke(colour = MapArtwork.OUTLINE, width = width + 2.5f / zoom)
            canvas.drawCircle(ring.x, ring.y, ring.radius, line)
            stroke(colour = colour, width = width)
            canvas.drawCircle(ring.x, ring.y, ring.radius, line)
        } else {
            ramps(
                canvas, draft.roads, shapes.roads, zoom, if (draft.conflicts.isEmpty()) colour else BLUE,
                draft.conflicts, arrows = true)
            for ((i, lane) in shapes.lanes.withIndex()) {
                for (outline in listOf(true, false)) {
                    stroke(if (outline) MapArtwork.OUTLINE else YELLOW, maxOf(2f, 2 / zoom) + if (outline) 1.5f / zoom else 0f)
                    canvas.drawPath(lane, line)
                }
                RoadArrow.of(draft.lanes[i].toFloatArray())?.let { art.direction(canvas, it, zoom) }
            }
        }
        val meets = ring?.meets ?: draft.meets
        line.strokeWidth = 2 / zoom
        line.color = MapArtwork.OUTLINE
        fill.color = if (draft.allowed) YELLOW else Color.WHITE
        for (i in 0 until meets.size - 1 step 2) {
            canvas.drawCircle(meets[i], meets[i + 1], 5 / zoom, fill)
            canvas.drawCircle(meets[i], meets[i + 1], 5 / zoom, line)
        }
    }

    // Draw the upper deck last, including its outline. The catalogue and
    // the full-size preview use the same drawing. `colour` paints every
    // road; without it each deck has its own. With `arrows`, one-way roads
    // show their arrows and conflicts show as a large red cross.
    fun ramps(
        canvas: Canvas, roads: List<LayoutRoad>, paths: List<Path>, zoom: Float, colour: Int? = null,
        conflicts: List<Float> = emptyList(), arrows: Boolean = false,
    ) {
        val blocked = (2 until conflicts.size step 3).map { conflicts[it].toInt() }.toSet()
        for (raised in listOf(false, true)) {
            val layer = roads.indices.filter { roads[it].raised == raised }
            val surface = colour ?: if (raised) RAISED else GROUND
            for (outline in listOf(true, false)) {
                for (index in layer) {
                    val width = maxOf(roads[index].width, 1.6f / zoom)
                    stroke(
                        if (outline) MapArtwork.OUTLINE else if (index in blocked) RED else surface,
                        width + if (outline) 2 / zoom else 0f)
                    canvas.drawPath(paths[index], line)
                }
            }
            if (arrows) {
                for (index in layer) {
                    if (!roads[index].oneWay) continue
                    RoadArrow.of(roads[index].points.toFloatArray())?.let { art.direction(canvas, it, zoom) }
                }
            }
        }
        for (i in 0 until conflicts.size - 2 step 3) {
            val x = conflicts[i]
            val y = conflicts[i + 1]
            val radius = (if (arrows) 7 else 3) / zoom
            fill.color = RED
            canvas.drawCircle(x, y, radius, fill)
            stroke(MapArtwork.OUTLINE, 1.5f / zoom)
            canvas.drawCircle(x, y, radius, line)
            if (arrows) {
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
        private val GREEN = paint(0x44dbad)
        private val RED = paint(0xf24b44)
        private val BLUE = paint(0x9fc8df)
        private val YELLOW = paint(0xffd84d)
        private val RAISED = paint(0x85d7ff)
        private val GROUND = paint(0xffe9a8)
        // Interchanges in the catalogue and beside the hint, in one colour.
        val OVERVIEW = BLUE
    }
}
