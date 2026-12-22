package com.playroadwright

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.os.Build
import androidx.core.graphics.createBitmap
import androidx.core.graphics.withSave
import androidx.core.graphics.withTranslation
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.VehicleQuads
import com.playroadwright.game.VehicleSheet
import com.playroadwright.game.scenery.VehicleArt
import com.playroadwright.map.drawArt
import com.playroadwright.map.paint

// Draws every vehicle of one step in one call: a quad for each, showing
// its sprite from a sheet that is painted once. See VehicleSheet. Use one
// of these from one thread only.
class VehicleLayer(private val art: VehicleArt) {
    private class Painted(val sheet: VehicleSheet, val picture: Bitmap) {
        val paint = Paint(Paint.FILTER_BITMAP_FLAG).apply {
            shader = BitmapShader(picture, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
        }
    }

    private val sheets = HashMap<Pair<Float, Boolean>, Painted>()
    private val quads = VehicleQuads()
    private val clip = Rect()
    private val matrix = Matrix()
    private val from = FloatArray(8)
    private val to = FloatArray(8)
    private val image = Paint(Paint.FILTER_BITMAP_FLAG)
    // Where the quads of this frame go, while `draw` runs.
    private var canvas: Canvas? = null
    private var painted: Painted? = null
    private val vertices = VehicleQuads.Draw { corners, texture, count ->
        val canvas = canvas!!
        val painted = painted!!
        // A phone's graphics card draws such quads only from Android 10.
        if (!canvas.isHardwareAccelerated || Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            canvas.drawVertices(
                Canvas.VertexMode.TRIANGLES, count * 8, corners, 0, texture, 0, null, 0, INDICES, 0, count * 6, painted.paint)
        } else {
            oneByOne(canvas, painted.picture, corners, texture, count)
        }
    }

    // Draw the vehicles of `level`, on a canvas that counts in metres.
    // `levels` has the level of each of them, or is null when all are on
    // the ground. `positions` and `motion` are as in Status.
    fun draw(
        canvas: Canvas, positions: FloatArray, motion: FloatArray, zoom: Double, blend: Float,
        levels: ByteArray? = null, level: Int = 0, brakes: Boolean = true,
    ) {
        if (positions.isEmpty() || !canvas.getClipBounds(clip)) return
        clip.inset(-20, -20)
        // The pixels to a metre. A view's canvas starts at its own corner,
        // so its matrix is the view's drawing alone. Under a scaled parent
        // the sprite would be picked for the unscaled size: the vehicles
        // still show in the right place, but blurred when the parent
        // scales up, and sharper than needed when it scales down.
        @Suppress("DEPRECATION")
        canvas.getMatrix(matrix)
        val scale = VehicleSheet.scale(matrix.mapRadius(1f) * VehiclePose.growth(zoom))
        val painted = sheets.getOrPut(scale to (zoom >= art.detailFrom)) { paintSheet(scale, zoom >= art.detailFrom) }
        this.canvas = canvas
        this.painted = painted
        try {
            quads.fill(
                painted.sheet, positions, motion, zoom, blend,
                clip.left.toFloat(), clip.top.toFloat(), clip.right.toFloat(), clip.bottom.toFloat(), levels, level, brakes, vertices)
        } finally {
            this.canvas = null
            this.painted = null
        }
    }

    // Each sprite's picture, put on the corners of its quad.
    private fun oneByOne(canvas: Canvas, picture: Bitmap, corners: FloatArray, texture: FloatArray, count: Int) {
        for (i in 0 until count) {
            corners.copyInto(to, 0, i * 8, i * 8 + 8)
            texture.copyInto(from, 0, i * 8, i * 8 + 8)
            matrix.setPolyToPoly(from, 0, to, 0, 3)
            canvas.withSave {
                concat(matrix)
                clipRect(from[0], from[1], from[4], from[5])
                drawBitmap(picture, 0f, 0f, image)
            }
        }
    }

    // Paint every sprite of a sheet. The bitmap blends its pixels, as the
    // clear margin around each sprite smooths its edges.
    private fun paintSheet(scale: Float, detailed: Boolean): Painted {
        val sheet = VehicleSheet(art, scale, detailed)
        val picture = createBitmap(sheet.width, sheet.height)
        val canvas = Canvas(picture)
        val plain = Paint(Paint.ANTI_ALIAS_FLAG)
        val box = RectF()
        for (sprite in sheet.all) {
            canvas.withTranslation(sprite.x, sprite.y) {
                scale(scale, scale)
                val half = sprite.breadth / 2
                if (!detailed) {
                    plain.color = paint(sprite.look.far)
                    drawRect(-sprite.length, -half, 0f, half, plain)
                    return@withTranslation
                }
                drawArt(sprite.look.coats)
                if (sprite.brakes) {
                    plain.color = BRAKE_LIGHT
                    for (side in listOf(-1, 1)) {
                        val middle = side * (half - 0.5f)
                        box.set(-sprite.length, middle - 0.28f, -sprite.length + 0.4f, middle + 0.28f)
                        drawRoundRect(box, 0.12f, 0.12f, plain)
                    }
                }
            }
        }
        return Painted(sheet, picture)
    }

    private companion object {
        val INDICES = VehicleQuads.indices(VehicleQuads.CALL)
        // Phones show from close by who stands still.
        val BRAKE_LIGHT = paint(0xff2114)
    }
}
