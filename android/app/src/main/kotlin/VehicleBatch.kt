package com.playroadwright

import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Shader
import android.os.Build
import androidx.core.graphics.createBitmap
import androidx.core.graphics.withTranslation
import com.playroadwright.game.VehicleAtlas
import com.playroadwright.game.VehicleQuads
import com.playroadwright.game.VehicleSprites

// Draws small vehicles in one call: a quad for each, showing its sprite
// from an atlas that `body` paints once. See VehicleSprites. `body` draws
// a car or a bus with its body in the given rectangle, in metres.
class VehicleBatch(private val body: (Canvas, Float, Float, Float, Float, Boolean) -> Unit) {
    private val matrix = Matrix()
    private val atlas = VehicleAtlas()
    private val quads = VehicleQuads(atlas)
    private var paint: Paint? = null
    // Where the quads of this frame go, while `draw` runs.
    private var canvas: Canvas? = null
    private val vertices = VehicleQuads.Draw { corners, texture, count ->
        canvas!!.drawVertices(
            Canvas.VertexMode.TRIANGLES, count * 8, corners, 0, texture, 0, null, 0, INDICES, 0, count * 6, paint!!)
    }

    // Draw the vehicles of one step, or return false when they are too
    // big for sprites or this canvas cannot draw them in one call.
    fun draw(canvas: Canvas, positions: FloatArray, motion: FloatArray, zoom: Double, blend: Float, clip: Rect): Boolean {
        // A phone's graphics card draws such quads only from Android 10.
        if (canvas.isHardwareAccelerated && Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return false
        // The pixels to a metre. A view's canvas starts at its own corner,
        // so its matrix is the view's drawing alone. Under a scaled parent
        // the sprite would be picked for the unscaled size: the vehicles
        // still show in the right place, but blurred when the parent
        // scales up, and sharper than needed when it scales down.
        @Suppress("DEPRECATION")
        canvas.getMatrix(matrix)
        val size = VehicleSprites.size(zoom, matrix.mapRadius(1f).toDouble())
        if (size < 0) return false
        if (paint == null) paint = paint()
        this.canvas = canvas
        try {
            quads.fill(
                positions, motion, zoom, blend, size,
                clip.left.toFloat(), clip.top.toFloat(), clip.right.toFloat(), clip.bottom.toFloat(), vertices)
        } finally {
            this.canvas = null
        }
        return true
    }

    // Paint every sprite into the atlas, and the paint that draws quads
    // from it. The bitmap blends its pixels, as the clear margin around
    // each sprite smooths its edges.
    private fun paint(): Paint {
        val bitmap = createBitmap(atlas.width, atlas.height)
        val canvas = Canvas(bitmap)
        val shape = VehicleSprites.BODY
        for ((index, size) in VehicleSprites.SIZES.withIndex()) {
            val margin = VehicleSprites.margin(size).toFloat()
            val scale = (size / shape.width).toFloat()
            for ((left, bus) in listOf(0f to false, atlas.buses[index].toFloat() to true)) {
                canvas.withTranslation(left + margin, atlas.tops[index] + margin) {
                    scale(scale, scale)
                    body(this, 0f, 0f, shape.width.toFloat(), shape.height.toFloat(), bus)
                }
            }
        }
        val shader = BitmapShader(bitmap, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
        return Paint(Paint.FILTER_BITMAP_FLAG).apply { this.shader = shader }
    }

    private companion object {
        val INDICES = VehicleQuads.indices(VehicleQuads.CALL)
    }
}
