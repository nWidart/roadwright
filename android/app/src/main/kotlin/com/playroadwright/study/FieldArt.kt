package com.playroadwright.study

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import com.playroadwright.game.study.GroundField

// Paints the noise and the air over the ground, in metres.
internal class FieldArt {
    private var shown: GroundField.Shown? = null
    private var bitmap: Bitmap? = null
    private val place = RectF()
    private val smooth = Paint(Paint.FILTER_BITMAP_FLAG)

    // Show this field, or none. True when it is another one than before.
    fun show(next: GroundField.Shown?): Boolean {
        if (next === shown) return false
        shown = next
        // A new bitmap each time: the screen may still draw the last one.
        bitmap = next?.let {
            val side = it.picture.pixels.toInt()
            val ground = it.picture.ground
            place.set(ground.left, ground.top, ground.left + ground.side, ground.top + ground.side)
            Bitmap.createBitmap(it.colours, side, side, Bitmap.Config.ARGB_8888)
        }
        return true
    }

    fun draw(canvas: Canvas) {
        bitmap?.let { canvas.drawBitmap(it, null, place, smooth) }
    }
}
