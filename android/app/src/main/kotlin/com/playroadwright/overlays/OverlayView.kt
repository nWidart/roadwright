package com.playroadwright.overlays

import android.content.Context
import android.graphics.Canvas
import android.view.View
import com.playroadwright.BAR_FONT_SCALE
import com.playroadwright.game.overlays.TrafficOverlay
import com.playroadwright.game.study.GroundField
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.look
import com.playroadwright.study.FieldArt
import com.playroadwright.study.LinkNamesArt

// The map layer. What it shows on the lanes goes here, between the map and
// the traffic, over what a tool shows on the ground. The rest goes over the
// vehicles, which move in their own view above this one, so that view draws
// it from here at every frame, with `drawOver` and `drawTop`. During play
// only a change of band, shapes or camera needs a repaint. Ported from the
// iOS OverlayView.
class OverlayView(context: Context) : View(context) {
    private val density = resources.displayMetrics.density
    private val painter = OverlayPainter()
    private val pictures = OverlayPictures(painter)
    private val names = LinkNamesArt(minOf(resources.configuration.fontScale, BAR_FONT_SCALE))
    private val ground = FieldArt()
    private var overlay: TrafficOverlay? = null
    private var camera = Camera(0.0, 0.0, 1.0)

    // Draws what lies on the ground under the layer, in metres at a zoom.
    // Call `invalidate` when that changes.
    var below: ((Canvas, Float) -> Unit)? = null

    // Show this reading from this camera. True when the traffic view has
    // to draw again, as the reading is another one than before.
    fun update(next: TrafficOverlay?, view: Camera, field: GroundField.Shown? = null): Boolean {
        val shown = overlay
        val changed = when {
            next == null || shown == null -> next !== shown
            else -> shown.geometry !== next.geometry || shown.groups != next.groups || shown.filter != next.filter ||
                shown.selected != next.selected || shown.survey !== next.survey || shown.freight != next.freight
        }
        if (changed || camera != view) invalidate()
        if (changed) overlay = next
        if (next == null) {
            painter.clear()
            pictures.clear()
        }
        camera = view
        names.place(overlay, camera, width / density, height / density)
        return ground.show(field) or changed
    }

    // What the layer shows on the lanes of one level. The ground has all of
    // it, as the raised roads cover theirs.
    fun drawLevel(canvas: Canvas, level: Int, zoom: Float) {
        val overlay = overlay?.takeIf { it.coversLanes } ?: return
        if (level == 0) painter.draw(canvas, overlay, zoom) else painter.drawDeck(canvas, overlay, level, zoom)
    }

    // The magnifier has a zoom of its own.
    private fun inLens(zoom: Float) = zoom != camera.zoom.toFloat()

    // What goes over the vehicles on the ground and under the raised roads:
    // the field, the plots and the freight.
    fun drawOver(canvas: Canvas, zoom: Float) {
        ground.draw(canvas)
        overlay?.takeUnless { it.coversLanes || it.survey != null }?.let { pictures.draw(canvas, it, zoom, inLens(zoom)) }
    }

    // What goes over all the levels, and over the signs.
    fun drawTop(canvas: Canvas, zoom: Float) {
        val overlay = overlay ?: return
        val lens = inLens(zoom)
        if (overlay.survey != null) pictures.draw(canvas, overlay, zoom, lens)
        painter.drawSelected(canvas, overlay, zoom)
        if (!lens) names.draw(canvas, zoom)
    }

    override fun onDraw(canvas: Canvas) {
        val zoom = camera.zoom.toFloat()
        canvas.scale(density, density)
        canvas.look(camera, width / density, height / density)
        below?.invoke(canvas, zoom)
        drawLevel(canvas, 0, zoom)
    }
}
