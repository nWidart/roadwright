package com.playroadwright.map

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import androidx.core.graphics.withTranslation
import com.playroadwright.buildings.FULL_ART
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.RoadArrow
import com.playroadwright.game.map.Bounds
import com.playroadwright.junctions.JunctionMap
import kotlin.math.roundToInt
import uniffi.roadwright_native.Plot

// Only draw the immutable snapshot here. The same painter runs on the map
// view and off the main thread for the overview. Its paints are not safe
// to share, so each thread keeps a painter of its own.
class MapArtwork(private val lots: LotArt) {
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    // The edge of a picked or placed building, with square corners.
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val image = Paint(Paint.FILTER_BITMAP_FLAG)
    private val clip = Rect()
    private val lot = RectF()
    private val shade = Path()
    private var edgeZoom = 0f
    private var edgeDash: DashPathEffect? = null

    // `zoom` is points for a metre and decides what is worth drawing.
    // `pixelsPerMetre` picks the size of the building art.
    fun draw(canvas: Canvas, shapes: MapShapes, zoom: Float, pixelsPerMetre: Float) {
        if (!canvas.getClipBounds(clip)) return
        val paths = shapes.paths
        val visible = Bounds(clip.left - 20.0, clip.top - 20.0, clip.right + 20.0, clip.bottom + 20.0)
        // The terrain includes trees under the river. Paint the banks
        // and water after the canopy to keep the crossing clear.
        fill.color = FERTILE
        for ((index, piece) in paths.terrain.withIndex()) {
            if (piece.kind == 3) canvas.drawPath(shapes.terrain[index], fill)
        }
        val trees = paths.trees
        for (i in trees.indices step 3) {
            val x = trees[i]
            val y = trees[i + 1]
            if (x < visible.minX || x > visible.maxX || y < visible.minY || y > visible.maxY) continue
            val r = trees[i + 2]
            fill.color = TREE_SHADOW
            canvas.drawCircle(x + 1, y + 2, r, fill)
            fill.color = if (i % 2 == 0) TREE else TREE_LIGHT
            canvas.drawCircle(x, y, r, fill)
        }
        for ((index, piece) in paths.terrain.withIndex()) {
            if (piece.kind == 3) continue
            val width = piece.width
            if (!piece.bounds.intersects(visible.inset(-width.toDouble(), -width.toDouble()))) continue
            val path = shapes.terrain[index]
            if (piece.kind == 2) {
                stroke(canvas, path, SAND, width + 10)
                stroke(canvas, path, DEEP_WATER, width + 2)
                stroke(canvas, path, WATER, width)
            } else {
                fill.color = if (piece.kind == 1) ROCK else WATER
                canvas.drawPath(path, fill)
            }
        }
        if (paths.locked) {
            // Shade everything in view but the tiles the player owns.
            shade.rewind()
            shade.fillType = Path.FillType.EVEN_ODD
            shade.addRect(
                visible.minX.toFloat(), visible.minY.toFloat(), visible.maxX.toFloat(), visible.maxY.toFloat(),
                Path.Direction.CW)
            for (tile in shapes.unlocked) shade.addRect(tile, Path.Direction.CW)
            fill.color = LOCKED
            canvas.drawPath(shade, fill)
        }
        // Ground roads cover the centre, leaving a pair of stone rails over water.
        for ((index, bridge) in paths.bridges.withIndex()) {
            if (!bridge.bounds.intersects(visible)) continue
            stroke(canvas, shapes.bridges[index], OUTLINE, bridge.width + 8)
            stroke(canvas, shapes.bridges[index], STONE, bridge.width + 6)
        }
        for ((level, deck) in paths.decks.withIndex()) {
            if (deck.roads.isEmpty()) continue
            if (level > 0) {
                // A raised road throws a shadow on what is under it.
                val offset = level * 2.5f
                canvas.withTranslation(offset, offset) {
                    for (index in deck.roads) {
                        val road = paths.roads[index]
                        if (!road.bounds.intersects(visible)) continue
                        stroke(this, shapes.roads[index], DECK_SHADOW, road.width + 4)
                    }
                }
            }
            for (index in deck.roads) {
                val road = paths.roads[index]
                if (road.bounds.intersects(visible)) stroke(canvas, shapes.roads[index], OUTLINE, road.width + 3)
            }
            for (index in deck.roads) {
                val road = paths.roads[index]
                if (!road.bounds.intersects(visible)) continue
                val ramp = shapes.ramps[index]
                if (ramp == null) {
                    stroke(canvas, shapes.roads[index], deck(level, surface(road.speed)), road.width)
                } else {
                    line.shader = ramp
                    stroke(canvas, shapes.roads[index], Color.BLACK, road.width)
                    line.shader = null
                }
            }
            if (zoom < MARKING_ZOOM) continue
            line.strokeCap = Paint.Cap.BUTT
            for (index in deck.markings) {
                val marking = paths.markings[index]
                if (!marking.bounds.intersects(visible)) continue
                val kind = marking.kind
                if (kind == 7 || kind == 8) {
                    // The edge of a bus lane: broken where others may cross it.
                    line.pathEffect = if (kind == 7) BUS_DASH else null
                    val width = if (kind == 7) maxOf(0.55f, 1.2f / zoom) else 0.32f
                    stroke(canvas, shapes.markings[index], JunctionMap.BLUE, width)
                    continue
                }
                line.pathEffect = if (kind == 2) SHORT_DASH else if (kind == 0) LONG_DASH else null
                val colour = if (marking.speed > 30) WHITE_PAINT else INK_PAINT
                stroke(canvas, shapes.markings[index], colour, maxOf(0.28f, 0.75f / zoom))
            }
            line.pathEffect = null
            line.strokeCap = Paint.Cap.ROUND
            for (index in deck.arrows) {
                val arrow = paths.directions[index]
                if (arrow.x < visible.minX || arrow.x > visible.maxX) continue
                if (arrow.y < visible.minY || arrow.y > visible.maxY) continue
                direction(canvas, arrow, zoom)
            }
        }
        for (place in paths.lots) {
            if (visible.intersects(place.bounds)) building(canvas, place.plot, pixelsPerMetre)
        }
    }

    // The arrow of a one-way road. It keeps its size on the screen.
    fun direction(canvas: Canvas, arrow: RoadArrow, zoom: Float) {
        if (arrow.length * zoom <= 24) return
        canvas.withTranslation(arrow.x, arrow.y) {
            rotate(Math.toDegrees(arrow.angle.toDouble()).toFloat())
            scale(1 / zoom, 1 / zoom)
            stroke(this, ARROW, Color.WHITE, 3.5f)
            stroke(this, ARROW, OUTLINE, 1.8f)
        }
    }

    // The front faces the road. Depth runs along the facing vector.
    fun building(canvas: Canvas, plot: Plot, pixelsPerMetre: Float) {
        val roof = lots.roof(plot.model.toInt(), pixelsPerMetre) ?: return
        canvas.withTranslation(plot.x, plot.y) {
            // Catalogue art faces down, while a facing angle of zero points right.
            rotate(Math.toDegrees(plot.facing.toDouble()).toFloat() - 90)
            // The art shows the lot and one metre around it.
            lot.set(-plot.width / 2 - 1, -plot.depth / 2 - 1, plot.width / 2 + 1, plot.depth / 2 + 1)
            drawBitmap(roof, null, lot, image)
        }
    }

    // A building the player picks or places: the same roof as the
    // finished lot, with an edge of `outline`, as 0xRRGGBB.
    fun building(canvas: Canvas, plot: Plot, zoom: Float, outline: Int) {
        building(canvas, plot, FULL_ART)
        canvas.withTranslation(plot.x, plot.y) {
            // Catalogue art faces down, while a facing angle of zero points right.
            rotate(Math.toDegrees(plot.facing.toDouble()).toFloat() - 90)
            lot.set(-plot.width / 2, -plot.depth / 2, plot.width / 2, plot.depth / 2)
            fill.color = paint(outline, 0.22f)
            drawRect(lot, fill)
            edge.color = OUTLINE
            edge.strokeWidth = 4 / zoom
            drawRect(lot, edge)
            edge.color = paint(outline)
            edge.strokeWidth = 2.5f / zoom
            drawRect(lot, edge)
        }
    }

    // The edge of the player's land. These lines stay the same size over
    // both the overview and the detailed map.
    fun landBoundary(canvas: Canvas, shapes: MapShapes, zoom: Float) {
        val edge = shapes.boundary ?: return
        stroke(canvas, edge, paint(INK, 0.6f), 3 / zoom)
        if (edgeZoom != zoom) {
            edgeZoom = zoom
            edgeDash = DashPathEffect(floatArrayOf(6 / zoom, 6 / zoom), 0f)
        }
        line.pathEffect = edgeDash
        stroke(canvas, edge, paint(0xfff8dc), 1.5f / zoom)
        line.pathEffect = null
    }

    private fun stroke(canvas: Canvas, path: Path, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawPath(path, line)
    }

    companion object {
        // Closer than this, the map shows lane markings and is drawn
        // fresh. Further out it shows a picture made in advance.
        const val MARKING_ZOOM = 0.65f
        // The red of a building that would go, as 0xRRGGBB.
        const val REMOVING = 0xf24b44
        val GRASS = paint(0xa8d672)
        val OUTLINE = paint(INK)
        // What the overview paints over the ground beyond its picture
        // when some land is locked.
        val LOCKED = paint(INK, 0.18f)
        private val WATER = paint(0x74c7ec)
        private val DEEP_WATER = paint(0x3f93c4)
        private val SAND = paint(0xf3e3a6)
        private val ROCK = paint(0xa3a8bc)
        private val FERTILE = paint(0x73c44b)
        private val TREE = paint(0x5fb04e)
        private val TREE_LIGHT = paint(0x72bf5a)
        private val TREE_SHADOW = paint(0x438852)
        private val STONE = paint(0xf7edd7)
        private val DECK_SHADOW = paint(0x242441, 0.3f)
        private val WHITE_PAINT = paint(0xffffff, 0.52f)
        private val INK_PAINT = paint(INK, 0.52f)
        private val SHORT_DASH = DashPathEffect(floatArrayOf(2f, 3f), 0f)
        private val LONG_DASH = DashPathEffect(floatArrayOf(4f, 3f), 0f)
        private val BUS_DASH = DashPathEffect(floatArrayOf(4f, 2f), 0f)
        private val ARROW = Path().apply {
            moveTo(-5f, 0f)
            lineTo(5f, 0f)
            moveTo(1f, -3f)
            lineTo(5f, 0f)
            lineTo(1f, 3f)
        }

        // The colour of a road by its speed limit in metres a second.
        fun surface(speed: Float): Int {
            val kmh = (speed * 3.6f).roundToInt()
            return paint(
                when {
                    kmh >= 120 -> 0x69778f
                    kmh >= 90 -> 0xb3b0a4
                    kmh >= 70 -> 0xefbb78
                    kmh >= 50 -> 0xffe9a8
                    else -> 0xfbf7ec
                })
        }

        // A raised road has the colour of its level. `ground` is what it
        // has on the ground.
        fun deck(level: Int, ground: Int): Int = when (level) {
            1 -> paint(0x85d7ff)
            2 -> paint(0xc3acff)
            else -> ground
        }
    }
}
