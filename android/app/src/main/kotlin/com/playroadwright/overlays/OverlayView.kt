package com.playroadwright.overlays

import android.content.Context
import android.graphics.Canvas
import android.view.View
import androidx.core.view.isVisible
import com.playroadwright.game.overlays.TrafficOverlay
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.look

// The map layer, between the map and the traffic. During play only a
// change of band, shapes or camera needs a repaint. The vehicles move in
// their own view above this one. Ported from the iOS OverlayView.
class OverlayView(context: Context) : View(context) {
    private val density = resources.displayMetrics.density
    private val painter = OverlayPainter()
    private var overlay: TrafficOverlay? = null
    private var camera: Camera? = null

    init {
        isVisible = false
    }

    fun update(next: TrafficOverlay?, view: Camera) {
        isVisible = next != null
        val shown = overlay
        if (next == null) {
            overlay = null
            return
        }
        if (camera == view && shown != null && shown.geometry === next.geometry && shown.groups == next.groups &&
            shown.filter == next.filter && shown.selected == next.selected && shown.survey === next.survey
        ) {
            return
        }
        camera = view
        overlay = next
        invalidate()
    }

    // The same reading in the magnifier, which draws the map itself.
    fun drawLayer(canvas: Canvas, zoom: Float) {
        overlay?.let { painter.draw(canvas, it, zoom) }
    }

    // The part of the reading that lies on one level of the raised roads.
    fun drawDeck(canvas: Canvas, level: Int, zoom: Float) {
        overlay?.let { painter.drawDeck(canvas, it, level, zoom) }
    }

    override fun onDraw(canvas: Canvas) {
        val overlay = overlay ?: return
        val camera = camera ?: return
        canvas.scale(density, density)
        canvas.look(camera, width / density, height / density)
        painter.draw(canvas, overlay, camera.zoom.toFloat())
    }
}
