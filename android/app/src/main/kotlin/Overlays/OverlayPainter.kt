package com.playroadwright

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import androidx.core.graphics.withRotation
import androidx.core.graphics.withTranslation
import com.playroadwright.game.DemandSurvey
import com.playroadwright.game.MapLayer
import com.playroadwright.game.OverlayGeometry
import com.playroadwright.game.Point
import com.playroadwright.game.TrafficOverlay
import com.playroadwright.game.point
import kotlin.math.PI
import kotlin.math.hypot
import kotlin.math.log2
import uniffi.roadwright_native.FreightMap
import uniffi.roadwright_native.parkRadius

// Paints a reading of a map layer in metres, on a canvas that looks at
// the map. Ported from the drawing of the iOS TrafficOverlay and
// TownLayers. It keeps the paths of the last shapes it painted.
class OverlayPainter {
    private var geometry: OverlayGeometry? = null
    private var paths: List<Path> = emptyList()
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val clip = Rect()
    private val box = RectF()
    private val path = Path()

    fun draw(canvas: Canvas, overlay: TrafficOverlay, zoom: Float) {
        if (geometry !== overlay.geometry) {
            geometry = overlay.geometry
            paths = overlay.geometry.lines.map { it.points.path() }
        }
        canvas.getClipBounds(clip)
        val survey = overlay.survey
        val freight = overlay.freight
        when {
            survey != null -> return drawDemand(canvas, overlay, survey, zoom)
            freight != null -> return drawFreight(canvas, overlay, freight, zoom)
            overlay.geometry.lines.isEmpty() -> drawPlots(canvas, overlay, zoom)
            else -> drawRoads(canvas, overlay, zoom)
        }
        val selected = overlay.selected ?: return
        val at = overlay.position(selected)
        val x = at.x.toFloat()
        val y = at.y.toFloat()
        line(OUTLINE, 5 / zoom)
        canvas.drawCircle(x, y, 16 / zoom, stroke)
        line(WHITE, 2 / zoom)
        canvas.drawCircle(x, y, 16 / zoom, stroke)
    }

    private fun line(colour: Int, width: Float) {
        stroke.color = colour
        stroke.strokeWidth = width
    }

    private fun drawRoads(canvas: Canvas, overlay: TrafficOverlay, zoom: Float) {
        val bands = overlay.layer.scale.bands
        val lines = overlay.geometry.lines
        val edge = maxOf(0.9, 1.0 / zoom)
        // Outline the whole deck first. When lanes overlap at low zoom,
        // leave the slowest or busiest one visible.
        for (deck in overlay.geometry.decks) {
            val fills = List(bands.size) { mutableListOf<Int>() }
            for (i in deck) {
                if (!overlay.visible(i)) continue
                val width = lines[i].strokeWidth(zoom.toDouble())
                val reach = lines[i].bounds.inset(-(width / 2 + edge), -(width / 2 + edge))
                if (reach.maxX < clip.left || reach.minX > clip.right || reach.maxY < clip.top || reach.minY > clip.bottom) {
                    continue
                }
                line(OUTLINE, (width + 2 * edge).toFloat())
                canvas.drawPath(paths[i], stroke)
                fills[overlay.groups[i]] += i
            }
            for ((band, found) in fills.withIndex()) {
                if (found.isEmpty()) continue
                for (i in found) {
                    line(paint(bands[band].rgb), lines[i].strokeWidth(zoom.toDouble()).toFloat())
                    canvas.drawPath(paths[i], stroke)
                }
            }
        }
    }

    private fun drawPlots(canvas: Canvas, overlay: TrafficOverlay, zoom: Float) {
        val buildings = overlay.geometry.buildings
        val left = clip.left - 100f
        val top = clip.top - 100f
        val right = clip.right + 100f
        val bottom = clip.bottom + 100f
        val park = overlay.geometry.park
        if (overlay.filter == null && park != null) {
            path.rewind()
            for (i in overlay.groups.indices) {
                if (buildings[i * 6 + 3] != park.toFloat()) continue
                path.addCircle(buildings[i * 6], buildings[i * 6 + 1], PARK_REACH, Path.Direction.CW)
            }
            fill.color = paint(PARK, 0.16f)
            canvas.drawPath(path, fill)
            line(paint(PARK, 0.85f), maxOf(1f, 1 / zoom))
            canvas.drawPath(path, stroke)
        }
        val bands = overlay.layer.scale.bands
        line(OUTLINE, maxOf(0.8f, 0.6f / zoom))
        for (i in overlay.groups.indices) {
            if (!overlay.visible(i)) continue
            val base = i * 6
            val x = buildings[base]
            val y = buildings[base + 1]
            if (x < left || x >= right || y < top || y >= bottom) continue
            val w = buildings[base + 4]
            val h = buildings[base + 5]
            box.set(-w / 2, -h / 2, w / 2, h / 2)
            fill.color = paint(bands[overlay.groups[i]].rgb)
            canvas.withTranslation(x, y) {
                withRotation(Math.toDegrees(buildings[base + 2] - PI / 2).toFloat()) {
                    drawRect(box, fill)
                    drawRect(box, stroke)
                }
            }
        }
    }

    private fun drawDemand(canvas: Canvas, overlay: TrafficOverlay, survey: DemandSurvey, zoom: Float) {
        val bands = overlay.layer.scale.bands
        val selected = overlay.selected
        val markers = if (selected != null) {
            val route = survey.corridors[selected]
            arc(
                canvas, overlay.layer, route.home, route.work, paint(bands[route.key.band].rgb),
                minOf(10f, 1.5f + 1.4f * log2(route.count + 1f)) / zoom, zoom)
            route.members.values
        } else {
            survey.markers
        }
        val margin = 12 / zoom
        for (marker in markers) {
            val x = marker.at.x.toFloat()
            val y = marker.at.y.toFloat()
            if (x < clip.left - margin || x >= clip.right + margin || y < clip.top - margin || y >= clip.bottom + margin) {
                continue
            }
            val magnitude = log2(marker.count + 1f)
            val r = (if (zoom < 0.5f) minOf(7f, 3 + 0.6f * magnitude) else minOf(10f, 4 + magnitude)) / zoom
            fill.color = paint(bands[marker.band].rgb)
            line(WHITE, 2 / zoom)
            if (marker.home) {
                canvas.drawCircle(x, y, r, fill)
                canvas.drawCircle(x, y, r, stroke)
            } else {
                canvas.drawRect(x - r, y - r, x + r, y + r, fill)
                canvas.drawRect(x - r, y - r, x + r, y + r, stroke)
            }
        }
    }

    private fun drawFreight(canvas: Canvas, overlay: TrafficOverlay, freight: FreightMap, zoom: Float) {
        val bands = overlay.layer.scale.bands
        val links = freight.links
        for (i in overlay.groups.indices) {
            if (!overlay.visible(i) || i == overlay.selected) continue
            arc(
                canvas, overlay.layer, links.point(i * 5), links.point(i * 5 + 2), paint(bands[overlay.groups[i]].rgb),
                maxOf(1.3f, 2.8f / zoom), zoom)
        }
        val i = overlay.selected ?: return
        arc(
            canvas, overlay.layer, links.point(i * 5), links.point(i * 5 + 2), paint(bands[overlay.groups[i]].rgb),
            maxOf(2.6f, 6 / zoom), zoom)
    }

    // A bent line from `a` to `b` with an arrow in its middle.
    private fun arc(canvas: Canvas, layer: MapLayer, a: Point, b: Point, colour: Int, width: Float, zoom: Float) {
        val dx = (b.x - a.x).toFloat()
        val dy = (b.y - a.y).toFloat()
        val length = hypot(dx, dy)
        if (length <= 0) return
        val bend = minOf(0.14f, 40 / length)
        val ax = a.x.toFloat()
        val ay = a.y.toFloat()
        val bx = b.x.toFloat()
        val by = b.y.toFloat()
        val cx = (ax + bx) / 2 - dy * bend
        val cy = (ay + by) / 2 + dx * bend
        path.rewind()
        path.moveTo(ax, ay)
        path.quadTo(cx, cy, bx, by)
        line(OUTLINE, width + 2 / zoom)
        canvas.drawPath(path, stroke)
        line(colour, width)
        canvas.drawPath(path, stroke)
        fill.color = colour
        if (layer == MapLayer.LOGISTICS) canvas.drawCircle(bx, by, maxOf(3f, 5 / zoom), fill)
        if (length * zoom <= 36) return
        val x = (ax + 2 * cx + bx) / 4
        val y = (ay + 2 * cy + by) / 4
        val scale = (5 / zoom + width / 3) / length
        val u = dx * scale
        val v = dy * scale
        path.rewind()
        path.moveTo(x + u, y + v)
        path.lineTo(x - u - v, y - v + u)
        path.lineTo(x - u + v, y - v - u)
        path.close()
        canvas.drawPath(path, fill)
        line(OUTLINE, 1.5f / zoom)
        canvas.drawPath(path, stroke)
    }

    private companion object {
        val OUTLINE = paint(0x2b334f)
        val WHITE = paint(0xffffff)
        // The green of a park's reach.
        const val PARK = 0x1a8c33
        val PARK_REACH = parkRadius()
    }
}
