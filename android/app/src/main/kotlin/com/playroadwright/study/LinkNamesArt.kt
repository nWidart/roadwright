package com.playroadwright.study

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import androidx.core.graphics.withSave
import com.playroadwright.game.map.Point
import com.playroadwright.game.overlays.TrafficOverlay
import com.playroadwright.game.study.LinkNames
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.MapArtwork

// What the freight links of a picked building carry, over their middles.
// `scale` is how much larger than usual the player reads text.
internal class LinkNamesArt(private val scale: Float) {
    private val words = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = 12 * scale
        typeface = Typeface.DEFAULT_BOLD
        textAlign = Paint.Align.CENTER
        strokeWidth = 3 * scale
        strokeJoin = Paint.Join.ROUND
    }
    private val rise = -(words.ascent() + words.descent()) / 2
    private var overlay: TrafficOverlay? = null
    private var camera: Camera? = null
    private var width = 0f
    private var height = 0f
    private var names = emptyList<String>()
    // Where the middle of each name is, on the map in metres.
    private var places = emptyList<Point>()

    // Work out where the names go, on a view `width` by `height` points.
    fun place(next: TrafficOverlay?, view: Camera, width: Float, height: Float) {
        if (next === overlay && view == camera && width == this.width && height == this.height) return
        overlay = next
        camera = view
        this.width = width
        this.height = height
        val captions = next?.captions.orEmpty()
        val links = next?.freight?.links.orEmpty()
        // The names keep apart by their own size, so count in that.
        val middles = captions.mapIndexed { i, caption ->
            if (caption == null) return@mapIndexed null
            val x = (links[i].middleX - view.x) * view.zoom + width / 2
            val y = (links[i].middleY - view.y) * view.zoom + height / 2
            if (x < 0 || y < 0 || x > width || y > height) return@mapIndexed null
            // Keep the whole name on a narrow screen.
            val half = words.measureText(caption) / 2 + 6.0
            Point(maxOf(half, minOf(x, width - half)) / scale, y / scale)
        }
        val shown = LinkNames.places(middles).withIndex().mapNotNull { (i, place) -> place?.let { captions[i]!! to it } }
        names = shown.map { it.first }
        places = shown.map { (_, at) ->
            Point(
                (at.x * scale - width / 2) / view.zoom + view.x, ((at.y - 14) * scale - height / 2) / view.zoom + view.y)
        }
    }

    // On a canvas in metres.
    fun draw(canvas: Canvas, zoom: Float) {
        for (i in names.indices) canvas.withSave {
            translate(places[i].x.toFloat(), places[i].y.toFloat())
            scale(1 / zoom, 1 / zoom)
            // The edge first, so that it never eats a letter.
            words.style = Paint.Style.STROKE
            words.color = MapArtwork.OUTLINE
            drawText(names[i], 0f, rise, words)
            words.style = Paint.Style.FILL
            words.color = Color.WHITE
            drawText(names[i], 0f, rise, words)
        }
    }
}
