package com.playroadwright.roads.advanced

import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import androidx.core.graphics.withRotation
import androidx.core.graphics.withTranslation
import com.playroadwright.game.RoadArrow
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.paint

// What the road edit tools draw over the map, in metres, as the iOS map
// draws them: the roads an edit would make, pins, kerb markers and the
// marks on the roads a tool works on. One for each partner.
class RoadEditDrawing {
    val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val clip = Rect()
    private val scratch = Path()
    // The outline of each road, for the tools that work on kerbs, made
    // once for each map and only for the roads that show.
    private var edges: Pair<MapShapes, Array<Path?>>? = null
    private val edgeMaker = Paint().apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.BUTT
        strokeJoin = Paint.Join.ROUND
    }
    private var dash: Pair<Float, DashPathEffect>? = null

    fun arrow(canvas: Canvas, art: MapArtwork, line: FloatArray, zoom: Float) {
        RoadArrow.of(line)?.let { art.direction(canvas, it, zoom) }
    }

    // What the map shows a road tool: the arrows of one-way roads where
    // the map has no lane markings, the open road ends for a reshape, and
    // the dashed kerbs of every road for the lane tools.
    fun targets(canvas: Canvas, shapes: MapShapes, art: MapArtwork, mode: RoadEditMode, zoom: Float) {
        if (!canvas.getClipBounds(clip)) return
        val margin = 10 / zoom
        val left = clip.left - margin
        val top = clip.top - margin
        val right = clip.right + margin
        val bottom = clip.bottom + margin
        if (zoom < MapArtwork.MARKING_ZOOM) {
            for (arrow in shapes.paths.directions) {
                if (arrow.x in left..right && arrow.y in top..bottom) art.direction(canvas, arrow, zoom)
            }
        }
        if (mode == RoadEditMode.RESHAPE) {
            for (end in shapes.paths.ends) {
                if (end.x in left..right && end.y in top..bottom) {
                    ring(canvas, end.x, end.y, 6f, MapArtwork.deck(end.level, YELLOW), zoom)
                }
            }
        } else if (mode.widening || mode == RoadEditMode.REMOVE_LANE || mode == RoadEditMode.PAINT) {
            val made = edges?.takeIf { it.first === shapes }?.second ?: arrayOfNulls<Path>(shapes.roads.size).also {
                edges = shapes to it
            }
            line.pathEffect = dashes(zoom)
            line.strokeCap = Paint.Cap.BUTT
            line.color = YELLOW
            line.strokeWidth = 1.5f / zoom
            for (i in shapes.paths.roads.indices) {
                val road = shapes.paths.roads[i]
                val box = road.bounds
                if (box.maxX < left || box.minX > right || box.maxY < top || box.minY > bottom) continue
                if (road.width * zoom < 7) continue
                val edge = made[i] ?: Path().also {
                    edgeMaker.strokeWidth = road.width
                    edgeMaker.getFillPath(shapes.roads[i], it)
                    made[i] = it
                }
                canvas.drawPath(edge, line)
            }
            line.pathEffect = null
            line.strokeCap = Paint.Cap.ROUND
        }
    }

    private fun dashes(zoom: Float): DashPathEffect {
        dash?.let { (at, effect) -> if (at == zoom) return effect }
        return DashPathEffect(floatArrayOf(4 / zoom, 5 / zoom), 0f).also { dash = zoom to it }
    }

    // A road an edit would make, outlined, with its arrow when one-way.
    fun ghost(canvas: Canvas, art: MapArtwork, path: Path, points: FloatArray, width: Float, oneWay: Boolean, colour: Int, zoom: Float) {
        stroke(canvas, path, MapArtwork.OUTLINE, width + 4)
        stroke(canvas, path, colour, width)
        if (oneWay) arrow(canvas, art, points, zoom)
    }

    fun stroke(canvas: Canvas, path: Path, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawPath(path, line)
    }

    // A pin, as the street tool draws its start.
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

    // A ring of `radius` points with a dark edge, as iOS marks a target.
    fun ring(canvas: Canvas, x: Float, y: Float, radius: Float, colour: Int, zoom: Float) {
        val r = radius / zoom
        line.color = MapArtwork.OUTLINE
        line.strokeWidth = 5 / zoom
        canvas.drawCircle(x, y, r, line)
        line.color = colour
        line.strokeWidth = 2.5f / zoom
        canvas.drawCircle(x, y, r, line)
    }

    // The yellow marker that points out of the kerb a lane goes on.
    fun kerb(canvas: Canvas, x: Float, y: Float, outward: List<Float>, zoom: Float) {
        if (outward.size != 2) return
        val tipX = x + outward[0] * 19 / zoom
        val tipY = y + outward[1] * 19 / zoom
        scratch.rewind()
        scratch.moveTo(x, y)
        scratch.lineTo(tipX, tipY)
        stroke(canvas, scratch, MapArtwork.OUTLINE, 6 / zoom)
        stroke(canvas, scratch, YELLOW, 3 / zoom)
        ring(canvas, tipX, tipY, 5f, YELLOW, zoom)
    }

    // The buildings an edit moves in green, the ones it would knock down
    // in red, and those that would hear more noise in purple: x, y,
    // angle, width, depth and kind for each.
    fun buildingEffects(canvas: Canvas, buildings: List<Float>, zoom: Float) {
        for (i in 0..buildings.size - 6 step 6) {
            val width = buildings[i + 3]
            val depth = buildings[i + 4]
            val colour = when (buildings[i + 5]) {
                0f -> GREEN
                1f -> RED
                else -> PURPLE
            }
            canvas.withTranslation(buildings[i], buildings[i + 1]) {
                withRotation(Math.toDegrees(buildings[i + 2].toDouble()).toFloat()) {
                    fill.color = colour and 0x00ffffff or (0x8c shl 24)
                    drawRect(-depth / 2, -width / 2, depth / 2, width / 2, fill)
                    line.color = colour
                    line.strokeWidth = 2 / zoom
                    drawRect(-depth / 2, -width / 2, depth / 2, width / 2, line)
                }
            }
        }
    }

    companion object {
        val YELLOW = paint(0xffd84d)
        val RED = paint(0xde4946)
        val GREEN = paint(0x44dbad)
        val PURPLE = paint(0xaa77ee)
    }
}
