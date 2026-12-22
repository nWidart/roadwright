package com.playroadwright.overlays

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import androidx.core.graphics.withRotation
import androidx.core.graphics.withTranslation
import com.playroadwright.game.map.Point
import com.playroadwright.game.overlays.DemandSurvey
import com.playroadwright.game.overlays.OverlayGeometry
import com.playroadwright.game.overlays.TrafficOverlay
import com.playroadwright.map.INK
import com.playroadwright.map.paint
import com.playroadwright.map.path
import kotlin.math.PI
import kotlin.math.hypot
import kotlin.math.log2
import uniffi.roadwright_native.FreightLayer
import uniffi.roadwright_native.FreightLink
import uniffi.roadwright_native.FreightState

// Paints a reading of a map layer in metres, on a canvas that looks at
// the map. Ported from the drawing of the iOS TrafficOverlay and
// TownLayers. It keeps the paths of the last shapes it painted.
class OverlayPainter {
    private var geometry: OverlayGeometry? = null
    private var paths: List<Path> = emptyList()
    // How far parks reach, the same for every reading of one geometry.
    private val parks = Path()
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val clip = Rect()
    private val box = RectF()
    private val path = Path()

    // Forget the last shapes, and with them the map of their town.
    fun clear() {
        geometry = null
        paths = emptyList()
        parks.rewind()
    }

    fun draw(canvas: Canvas, overlay: TrafficOverlay, zoom: Float) {
        if (geometry !== overlay.geometry) {
            geometry = overlay.geometry
            paths = overlay.geometry.lines.map { it.points.path() }
            parks.rewind()
            val park = overlay.geometry.park?.toFloat()
            val buildings = overlay.geometry.buildings
            if (park != null) {
                for (base in buildings.indices step 6) {
                    if (buildings[base + 3] == park) {
                        parks.addCircle(buildings[base], buildings[base + 1], overlay.geometry.parkReach, Path.Direction.CW)
                    }
                }
            }
        }
        canvas.getClipBounds(clip)
        val survey = overlay.survey
        val freight = overlay.freight
        when {
            survey != null -> drawDemand(canvas, overlay, survey, zoom)
            freight != null -> drawFreight(canvas, overlay, freight, zoom)
            overlay.showsField -> {}
            overlay.geometry.lines.isEmpty() -> drawPlots(canvas, overlay, zoom)
            else -> drawRoads(canvas, overlay, zoom)
        }
    }

    // The ring around the match that Find next shows. It goes over all the
    // roads, also the raised ones.
    fun drawSelected(canvas: Canvas, overlay: TrafficOverlay, zoom: Float) {
        if (overlay.survey != null || overlay.freight != null) return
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

    // The roads of one level, over the raised roads that hide them.
    fun drawDeck(canvas: Canvas, overlay: TrafficOverlay, level: Int, zoom: Float) {
        if (geometry !== overlay.geometry || overlay.survey != null || overlay.freight != null) return
        canvas.getClipBounds(clip)
        drawRoads(canvas, overlay, zoom, level..level)
    }

    private fun drawRoads(
        canvas: Canvas, overlay: TrafficOverlay, zoom: Float, levels: IntRange = overlay.geometry.decks.indices,
    ) {
        val bands = overlay.layer.scale.bands
        val lines = overlay.geometry.lines
        val edge = maxOf(0.9, 1.0 / zoom)
        // Outline the whole deck first. When lanes overlap at low zoom,
        // leave the slowest or busiest one visible.
        fun shows(i: Int): Boolean {
            if (!overlay.visible(i)) return false
            val bounds = lines[i].bounds
            val reach = lines[i].strokeWidth(zoom.toDouble()) / 2 + edge
            return bounds.maxX + reach >= clip.left && bounds.minX - reach <= clip.right &&
                bounds.maxY + reach >= clip.top && bounds.minY - reach <= clip.bottom
        }
        for (deck in levels.mapNotNull(overlay.geometry.decks::getOrNull)) {
            for (i in deck) {
                if (!shows(i)) continue
                line(OUTLINE, (lines[i].strokeWidth(zoom.toDouble()) + 2 * edge).toFloat())
                canvas.drawPath(paths[i], stroke)
            }
            for (band in bands.indices) {
                stroke.color = paint(bands[band].rgb)
                for (i in deck) {
                    if (overlay.groups[i] != band || !shows(i)) continue
                    stroke.strokeWidth = lines[i].strokeWidth(zoom.toDouble()).toFloat()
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
        if (overlay.filter == null && overlay.geometry.park != null) {
            fill.color = paint(PARK, 0.16f)
            canvas.drawPath(parks, fill)
            line(paint(PARK, 0.85f), maxOf(1f, 1 / zoom))
            canvas.drawPath(parks, stroke)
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
                canvas, route.home, route.work, paint(bands[route.key.band].rgb),
                minOf(10f, 1.5f + 1.4f * log2(route.count + 1f)) / zoom, zoom)
            route.members.values
        } else {
            survey.markers
        }
        val margin = 12 / zoom
        line(WHITE, 2 / zoom)
        for (marker in markers) {
            val x = marker.at.x.toFloat()
            val y = marker.at.y.toFloat()
            if (x < clip.left - margin || x >= clip.right + margin || y < clip.top - margin || y >= clip.bottom + margin) {
                continue
            }
            val magnitude = log2(marker.count + 1f)
            val r = (if (zoom < 0.5f) minOf(7f, 3 + 0.6f * magnitude) else minOf(10f, 4 + magnitude)) / zoom
            fill.color = paint(bands[marker.band].rgb)
            if (marker.home) {
                canvas.drawCircle(x, y, r, fill)
                canvas.drawCircle(x, y, r, stroke)
            } else {
                canvas.drawRect(x - r, y - r, x + r, y + r, fill)
                canvas.drawRect(x - r, y - r, x + r, y + r, stroke)
            }
        }
    }

    private fun drawFreight(canvas: Canvas, overlay: TrafficOverlay, freight: FreightLayer, zoom: Float) {
        for (i in overlay.groups.indices) {
            if (overlay.visible(i) && i != overlay.selected) drawLink(canvas, freight.links[i], freight.states[overlay.groups[i]], zoom, 1f)
        }
        overlay.selected?.let { drawLink(canvas, freight.links[it], freight.states[overlay.groups[it]], zoom, 2f) }
    }

    // A dot marks the buyer, and an arrow half way shows how the goods go.
    private fun drawLink(canvas: Canvas, link: FreightLink, state: FreightState, zoom: Float, wide: Float) {
        val dx = link.toX - link.fromX
        val dy = link.toY - link.fromY
        val length = hypot(dx, dy)
        if (length <= 0) return
        val colour = state.colour.toInt()
        val edge = paint(INK, 0.55f * state.alpha)
        path.rewind()
        path.moveTo(link.fromX, link.fromY)
        path.quadTo(link.controlX, link.controlY, link.toX, link.toY)
        line(edge, wide * maxOf(2.2f, 4.5f / zoom))
        canvas.drawPath(path, stroke)
        line(paint(colour, 0.92f * state.alpha), wide * maxOf(1.3f, 2.8f / zoom))
        canvas.drawPath(path, stroke)
        val r = maxOf(3f, 5 / zoom)
        fill.color = paint(colour, state.alpha)
        canvas.drawCircle(link.toX, link.toY, r, fill)
        line(edge, maxOf(0.6f, 1.2f / zoom))
        arrow(canvas, link.middleX, link.middleY, dx * r * 1.6f / length, dy * r * 1.6f / length)
    }

    // A bent line from `a` to `b` with an arrow in its middle.
    private fun arc(canvas: Canvas, a: Point, b: Point, colour: Int, width: Float, zoom: Float) {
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
        if (length * zoom <= 36) return
        val x = (ax + 2 * cx + bx) / 4
        val y = (ay + 2 * cy + by) / 4
        val scale = (5 / zoom + width / 3) / length
        line(OUTLINE, 1.5f / zoom)
        arrow(canvas, x, y, dx * scale, dy * scale)
    }

    // Its point is at `u`, `v` from the middle.
    private fun arrow(canvas: Canvas, x: Float, y: Float, u: Float, v: Float) {
        path.rewind()
        path.moveTo(x + u, y + v)
        path.lineTo(x - u - v, y - v + u)
        path.lineTo(x - u + v, y - v - u)
        path.close()
        canvas.drawPath(path, fill)
        canvas.drawPath(path, stroke)
    }

    private companion object {
        val OUTLINE = paint(0x2b334f)
        val WHITE = paint(0xffffff)
        // The green of a park's reach.
        const val PARK = 0x1a8c33
    }
}
