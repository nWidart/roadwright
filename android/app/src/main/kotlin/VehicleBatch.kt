package com.playroadwright

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Shader
import android.os.Build
import androidx.core.graphics.createBitmap
import androidx.core.graphics.withTranslation
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.VehicleSprites
import kotlin.math.ceil

// Draws small vehicles in one call: a quad for each, showing its sprite
// from an atlas that `body` paints once. See VehicleSprites. `body` draws
// a car or a bus with its body in the given rectangle, in metres.
class VehicleBatch(private val body: (Canvas, Float, Float, Float, Float, Boolean) -> Unit) {
    private val matrix = Matrix()
    private val pose = VehiclePose()
    private var paint: Paint? = null
    // Where the car and the bus of each size sit in the atlas: the car at
    // the left, the bus beside it, and the top of both, in pixels.
    private val buses = FloatArray(VehicleSprites.SIZES.size)
    private val tops = FloatArray(VehicleSprites.SIZES.size)
    // The corners of each quad on the map and in the atlas. They grow
    // with the traffic, up to one call's worth, and are kept.
    private var corners = FloatArray(0)
    private var texture = FloatArray(0)

    // Draw the vehicles of one step, or return false when they are too
    // big for sprites or this canvas cannot draw them in one call.
    fun draw(canvas: Canvas, positions: FloatArray, motion: FloatArray, zoom: Double, blend: Float, clip: Rect): Boolean {
        // A phone's graphics card draws such quads only from Android 10.
        if (canvas.isHardwareAccelerated && Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return false
        // The pixels to a metre. A view's canvas starts at its own corner,
        // so its matrix is the view's drawing alone.
        @Suppress("DEPRECATION")
        canvas.getMatrix(matrix)
        val size = VehicleSprites.size(zoom, matrix.mapRadius(1f).toDouble())
        if (size < 0) return false
        val paint = paint ?: atlas().also { paint = it }
        val sprite = VehicleSprites.SIZES[size]
        val margin = VehicleSprites.margin(sprite).toFloat()
        val bounds = VehiclePose.body(zoom)
        // The quad is the body and the sprite's margin around it, in metres.
        val reach = margin * bounds.width.toFloat() / sprite.toFloat()
        val left = bounds.minX.toFloat() - reach
        val top = bounds.minY.toFloat() - reach
        val right = bounds.maxX.toFloat() + reach
        val bottom = bounds.maxY.toFloat() + reach
        val width = sprite.toFloat() + 2 * margin
        val height = 0.6f * sprite.toFloat() + 2 * margin
        val y = tops[size]
        var count = 0
        for (i in 0..positions.size - VehiclePose.STRIDE step VehiclePose.STRIDE) {
            pose.place(positions, motion, i, blend)
            if (pose.x < clip.left || pose.x > clip.right || pose.y < clip.top || pose.y > clip.bottom) continue
            if (count == CALL) {
                quads(canvas, count, paint)
                count = 0
            }
            if (count * 8 == corners.size) grow()
            val at = count * 8
            pose.corners(corners, at, left, top, right, bottom)
            val x = if (pose.isBus) buses[size] else 0f
            texture[at] = x
            texture[at + 1] = y
            texture[at + 2] = x + width
            texture[at + 3] = y
            texture[at + 4] = x + width
            texture[at + 5] = y + height
            texture[at + 6] = x
            texture[at + 7] = y + height
            count++
        }
        quads(canvas, count, paint)
        return true
    }

    private fun quads(canvas: Canvas, count: Int, paint: Paint) {
        if (count == 0) return
        canvas.drawVertices(
            Canvas.VertexMode.TRIANGLES, count * 8, corners, 0, texture, 0, null, 0, INDICES, 0, count * 6, paint)
    }

    private fun grow() {
        val quads = (corners.size / 8 * 2).coerceIn(256, CALL)
        corners = corners.copyOf(quads * 8)
        texture = texture.copyOf(quads * 8)
    }

    // Paint every size of car and bus, one row for each size, and the
    // paint that draws quads from them. The bitmap blends its pixels, as
    // the clear margin around each sprite smooths its edges.
    private fun atlas(): Paint {
        var width = 0
        var height = 0
        for ((index, sprite) in VehicleSprites.SIZES.withIndex()) {
            val margin = VehicleSprites.margin(sprite)
            val cell = ceil(sprite + 2 * margin).toInt()
            buses[index] = cell.toFloat()
            tops[index] = height.toFloat()
            width = maxOf(width, 2 * cell)
            height += ceil(0.6 * sprite + 2 * margin).toInt()
        }
        val bitmap = createBitmap(width, height)
        val canvas = Canvas(bitmap)
        for ((index, sprite) in VehicleSprites.SIZES.withIndex()) {
            val margin = VehicleSprites.margin(sprite).toFloat()
            // At scale 1, VehiclePose.body is 5 m by 3 m.
            val scale = sprite.toFloat() / 5f
            for ((left, bus) in listOf(0f to false, buses[index] to true)) {
                canvas.withTranslation(left + margin, tops[index] + margin) {
                    scale(scale, scale)
                    body(this, 0f, 0f, 5f, 3f, bus)
                }
            }
        }
        val shader = BitmapShader(bitmap, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
        return Paint(Paint.FILTER_BITMAP_FLAG).apply { this.shader = shader }
    }

    private companion object {
        // Quads in one call. Their corners are counted in shorts.
        const val CALL = 8192
        // Two triangles for each quad, from its four corners.
        val TRIANGLES = intArrayOf(0, 1, 2, 0, 2, 3)
        val INDICES = ShortArray(CALL * 6) { (it / 6 * 4 + TRIANGLES[it % 6]).toShort() }
    }
}
