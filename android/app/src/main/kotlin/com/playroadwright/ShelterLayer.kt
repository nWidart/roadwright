package com.playroadwright

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import androidx.core.graphics.createBitmap
import com.playroadwright.game.scenery.ShelterArt
import com.playroadwright.map.drawArt
import kotlin.math.ceil
import kotlin.math.log2
import kotlin.math.pow
import uniffi.roadwright_native.BusShelter

// The bus shelters with the people who wait there. Each shelter is a
// picture, painted once for each number of people and each size.
class ShelterLayer(private val art: ShelterArt) {
    private val pictures = HashMap<Pair<Int, Int>, Bitmap>()
    private val image = Paint(Paint.FILTER_BITMAP_FLAG)
    private val matrix = Matrix()
    private val clip = Rect()

    // Draw them on a canvas that counts in metres. `queues` says how many
    // people wait, by the index of the shelter.
    fun draw(canvas: Canvas, shelters: List<BusShelter>, queues: List<UInt>, zoom: Float, density: Float) {
        if (shelters.isEmpty() || zoom < art.shownFrom || !canvas.getClipBounds(clip)) return
        // From far away a shelter keeps the least size that can be seen.
        val growth = maxOf(1f, art.leastWidth / zoom / LENGTH)
        val size = ceil(log2(zoom * density * growth)).toInt().coerceIn(0, MOST)
        val scale = 2f.pow(size)
        for (it in shelters) {
            val reach = LENGTH * growth
            if (it.kerbX < clip.left - reach || it.kerbX > clip.right + reach) continue
            if (it.kerbY < clip.top - reach || it.kerbY > clip.bottom + reach) continue
            val waiting = (queues.getOrNull(it.index.toInt()) ?: 0u).toInt().coerceAtMost(art.people.size)
            val picture = pictures.getOrPut(waiting to size) { paint(waiting, scale) }
            val by = growth / scale
            // The art has x along the kerb, and its back up the picture.
            matrix.setValues(
                floatArrayOf(it.alongX * by, -it.alongY * by, it.kerbX, it.alongY * by, it.alongX * by, it.kerbY, 0f, 0f, 1f))
            matrix.preTranslate(-MIDDLE * scale, -BACK * scale)
            canvas.drawBitmap(picture, matrix, image)
        }
    }

    private fun paint(waiting: Int, scale: Float): Bitmap {
        val picture = createBitmap(ceil(2 * MIDDLE * scale).toInt(), ceil((BACK + 0.6f) * scale).toInt())
        val canvas = Canvas(picture)
        canvas.scale(scale, scale)
        canvas.translate(MIDDLE, BACK)
        canvas.drawArt(art.coats)
        for (person in art.people.take(waiting)) canvas.drawArt(person)
        return picture
    }

    private companion object {
        // A shelter in metres, and how far its picture reaches to each side
        // and to the back.
        const val LENGTH = 8.6f
        const val MIDDLE = 4.8f
        const val BACK = 2.8f
        // The sharpest picture has two to this many pixels for a metre.
        const val MOST = 5
    }
}
