package com.playroadwright.buildings

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.util.LruCache
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.core.graphics.createBitmap
import com.playroadwright.game.MapPaths
import com.playroadwright.game.buildings.Lot
import com.playroadwright.game.buildings.readLots
import com.playroadwright.map.paint
import kotlin.math.ceil

// The top-down picture of each building model, painted once from the
// shapes in lots.json and kept as a bitmap. The map and the overview
// worker both ask for pictures, each from its own thread.
class LotArt(private val read: () -> String) {
    private val lots: List<Lot> by lazy { readLots(read()) }

    // A zoomed-out lot may be just a few pixels wide. Keep a small picture
    // for those, so that nobody shrinks the full one for every single roof.
    private val roofs = object : LruCache<Int, Bitmap>(24 * 1024 * 1024) {
        override fun sizeOf(key: Int, value: Bitmap) = value.byteCount
    }

    // Read the file now, away from the main thread.
    fun warm() {
        lots
    }

    // The picture of a model for a map that shows this many pixels for a
    // metre. It covers the lot and one metre on each side. Null for a
    // model that has no art.
    fun roof(model: Int, pixelsPerMetre: Float): Bitmap? {
        val lot = lots.getOrNull(model) ?: return null
        val level = MapPaths.lotScale(pixelsPerMetre.toDouble()) ?: FULL
        val key = model * 16 + level
        roofs.get(key)?.let { return it }
        return render(lot, level).also { roofs.put(key, it) }
    }

    private fun render(lot: Lot, level: Int): Bitmap {
        // The shapes reach past the lot. The edge of the bitmap cuts off
        // what lies more than a metre outside it, as iOS does.
        val width = lot.width + 2
        val depth = lot.depth + 2
        val image = createBitmap(ceil(width * level).toInt(), ceil(depth * level).toInt())
        val canvas = Canvas(image)
        canvas.scale(level.toFloat(), level.toFloat())
        canvas.translate(width / 2, depth / 2)
        val fill = Paint(Paint.ANTI_ALIAS_FLAG)
        val shape = Path()
        // Paint each polygon on its own, as the web game and iOS do. Two
        // see-through shapes of one colour that overlap get darker there,
        // and two that wind opposite ways leave no hole.
        for (part in lot.fills) {
            fill.color = paint(part.color, part.alpha)
            for (points in part.polygons) {
                shape.rewind()
                shape.moveTo(points[0], points[1])
                for (i in 2 until points.size - 1 step 2) shape.lineTo(points[i], points[i + 1])
                shape.close()
                canvas.drawPath(shape, fill)
            }
        }
        return image
    }

    private companion object {
        // The full-size art, in pixels for each metre. iOS bakes four
        // points for a metre and shows them on a screen of three pixels
        // for a point.
        const val FULL = 12
    }
}

// Ask `roof` for this to get the full-size art at any zoom, for the few
// buildings that a catalogue or a preview shows.
const val FULL_ART = Float.MAX_VALUE

// The building art of the town, for the map, its cards and the sheets.
val LocalLots = staticCompositionLocalOf<LotArt> { error("PlayView provides the building art") }
