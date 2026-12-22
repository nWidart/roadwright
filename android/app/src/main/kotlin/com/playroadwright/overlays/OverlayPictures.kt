package com.playroadwright.overlays

import android.graphics.Canvas
import android.graphics.Picture
import androidx.core.graphics.withTranslation
import com.playroadwright.game.overlays.TrafficOverlay
import kotlin.math.ceil

// A layer of the whole town, kept as one drawing. The traffic view draws
// it at every frame, and must not go through all the plots and links each
// time. The map and the magnifier each have a zoom, so each has a drawing.
internal class OverlayPictures(private val painter: OverlayPainter) {
    private class Kept {
        var picture = Picture()
        var overlay: TrafficOverlay? = null
        var zoom = 0f
        var left = 0f
        var top = 0f
    }

    private val map = Kept()
    private val magnified = Kept()

    // Let go of the drawings and of the last readings, and with them the
    // map of their town.
    fun clear() {
        clear(map)
        clear(magnified)
    }

    private fun clear(kept: Kept) {
        if (kept.overlay == null) return
        kept.overlay = null
        kept.picture = Picture()
    }

    fun draw(canvas: Canvas, overlay: TrafficOverlay, zoom: Float, lens: Boolean) {
        val kept = if (lens) magnified else map
        // From here on in only the edges of plots depend on the zoom, and
        // those are as wide at every closer one.
        val near = if (overlay.survey == null && overlay.freight == null) minOf(zoom, 1f) else zoom
        if (kept.overlay !== overlay || kept.zoom != near) record(kept, overlay, near)
        canvas.withTranslation(kept.left, kept.top) { drawPicture(kept.picture) }
    }

    private fun record(kept: Kept, overlay: TrafficOverlay, zoom: Float) {
        val buildings = overlay.geometry.buildings
        val across = buildings.indices step 6
        val down = 1 until buildings.size step 6
        // A town may have no buildings yet.
        val left = across.minOfOrNull { buildings[it] } ?: 0f
        val top = down.minOfOrNull { buildings[it] } ?: 0f
        val right = across.maxOfOrNull { buildings[it] } ?: 0f
        val bottom = down.maxOfOrNull { buildings[it] } ?: 0f
        // Room for a plot, the reach of a park and the bend of a link, and
        // for a mark, which has its size on the screen.
        val room = 200f + 40f / zoom
        kept.overlay = overlay
        kept.zoom = zoom
        kept.left = left - room
        kept.top = top - room
        val wide = ceil(right + room - kept.left).toInt()
        val high = ceil(bottom + room - kept.top).toInt()
        val canvas = kept.picture.beginRecording(wide, high)
        canvas.translate(-kept.left, -kept.top)
        painter.draw(canvas, overlay, zoom)
        kept.picture.endRecording()
    }
}
