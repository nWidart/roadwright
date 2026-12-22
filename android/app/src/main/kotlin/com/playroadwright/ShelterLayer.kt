package com.playroadwright

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import androidx.core.graphics.createBitmap
import com.playroadwright.game.scenery.ShelterArt
import com.playroadwright.map.drawArt
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.log2
import kotlin.math.pow
import uniffi.roadwright_native.BusShelter

// The pictures of a bus shelter, one for each number of people who wait
// there, in every size. They are painted ahead of need.
class ShelterPictures(read: () -> ShelterArt) {
    private val art by lazy(read)

    // The pictures of one size, by the number of people. `scale` is in
    // pixels for each metre.
    internal class Painted(val scale: Float, val pictures: List<Bitmap>)

    internal val painted = PaintedAhead<Int, Painted> { size ->
        val scale = 2f.pow(size)
        Painted(scale, (0..art.people.size).map { paint(it, scale) })
    }

    // Pictures to show while the first ones are on their way.
    fun warm() = painted.paintNow(START)

    // The pictures of two to this many pixels for each metre, or those of
    // another size until they are painted. Null when there are none yet.
    internal fun of(size: Int): Painted? {
        val pictures = painted.get(size)
        // The next pinch may need the sizes beside it.
        if (size > 0) painted.ask(size - 1)
        if (size < MOST) painted.ask(size + 1)
        return pictures ?: painted.nearest { abs(it - size).toFloat() }
    }

    private fun paint(waiting: Int, scale: Float): Bitmap {
        val picture = createBitmap(ceil(2 * MIDDLE * scale).toInt(), ceil((BACK + 0.6f) * scale).toInt())
        val canvas = Canvas(picture)
        canvas.scale(scale, scale)
        canvas.translate(MIDDLE, BACK)
        canvas.drawArt(art.coats)
        for (person in art.people.take(waiting)) canvas.drawArt(person)
        picture.prepareToDraw()
        return picture
    }

    internal companion object {
        // How far a picture reaches to each side and to the back, in metres.
        const val MIDDLE = 4.8f
        const val BACK = 2.8f
        // The sharpest picture has two to this many pixels for a metre.
        const val MOST = 5
        private const val START = 2
    }
}

// Draws the bus shelters with the people who wait there.
class ShelterLayer(private val art: ShelterArt, private val shelters: ShelterPictures) {
    private val image = Paint(Paint.FILTER_BITMAP_FLAG)
    private val matrix = Matrix()
    private val clip = Rect()

    // Draw them on a canvas that counts in metres. `queues` says how many
    // people wait, by the index of the shelter.
    fun draw(canvas: Canvas, places: List<BusShelter>, queues: List<UInt>, zoom: Float, density: Float) {
        if (places.isEmpty() || zoom < art.shownFrom || !canvas.getClipBounds(clip)) return
        // From far away a shelter keeps the least size that can be seen.
        val growth = maxOf(1f, art.leastWidth / zoom / LENGTH)
        val painted = shelters.of(ceil(log2(zoom * density * growth)).toInt().coerceIn(0, ShelterPictures.MOST)) ?: return
        val by = growth / painted.scale
        for (it in places) {
            val reach = LENGTH * growth
            if (it.kerbX < clip.left - reach || it.kerbX > clip.right + reach) continue
            if (it.kerbY < clip.top - reach || it.kerbY > clip.bottom + reach) continue
            val waiting = (queues.getOrNull(it.index.toInt()) ?: 0u).toInt().coerceAtMost(art.people.size)
            // The art has x along the kerb, and its back up the picture.
            matrix.setValues(
                floatArrayOf(it.alongX * by, -it.alongY * by, it.kerbX, it.alongY * by, it.alongX * by, it.kerbY, 0f, 0f, 1f))
            matrix.preTranslate(-ShelterPictures.MIDDLE * painted.scale, -ShelterPictures.BACK * painted.scale)
            canvas.drawBitmap(painted.pictures[waiting], matrix, image)
        }
    }

    private companion object {
        // The length of a shelter in metres.
        const val LENGTH = 8.6f
    }
}
