package com.playroadwright.overlays

import android.content.Context
import android.graphics.Canvas
import android.view.View
import com.playroadwright.game.overlays.TrafficOverlay
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.look

// The map layer, between the map and the traffic, over what a tool shows
// on the ground. During play only a change of band, shapes or camera needs
// a repaint. The vehicles move in their own view above this one. Ported
// from the iOS OverlayView.
class OverlayView(context: Context) : View(context) {
    private val density = resources.displayMetrics.density
    private val painter = OverlayPainter()
    private var overlay: TrafficOverlay? = null
    private var camera = Camera(0.0, 0.0, 1.0)

    // Draws what lies on the ground under the layer, in metres at a zoom.
    // Call `invalidate` when that changes.
    var below: ((Canvas, Float) -> Unit)? = null

    // Show this reading from this camera. True when the reading is another
    // one than before.
    fun update(next: TrafficOverlay?, view: Camera): Boolean {
        val shown = overlay
        val changed = when {
            next == null || shown == null -> next !== shown
            else -> shown.geometry !== next.geometry || shown.groups != next.groups || shown.filter != next.filter ||
                shown.selected != next.selected || shown.survey !== next.survey
        }
        if (changed || camera != view) invalidate()
        if (changed) overlay = next
        if (next == null) painter.clear()
        camera = view
        return changed
    }

    // The part of the reading that lies on one level. The ground has all of
    // it, as the raised roads cover theirs.
    fun drawLevel(canvas: Canvas, level: Int, zoom: Float) {
        val overlay = overlay ?: return
        if (level == 0) painter.draw(canvas, overlay, zoom) else painter.drawDeck(canvas, overlay, level, zoom)
    }

    // What goes over all the levels.
    fun drawSelected(canvas: Canvas, zoom: Float) {
        overlay?.let { painter.drawSelected(canvas, it, zoom) }
    }

    override fun onDraw(canvas: Canvas) {
        val zoom = camera.zoom.toFloat()
        canvas.scale(density, density)
        canvas.look(camera, width / density, height / density)
        below?.invoke(canvas, zoom)
        drawLevel(canvas, 0, zoom)
    }
}
