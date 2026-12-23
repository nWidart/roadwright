package com.playroadwright.study

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.view.View
import androidx.compose.ui.graphics.toArgb
import androidx.core.graphics.withTranslation
import com.playroadwright.BAR_FONT_SCALE
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.screen
import com.playroadwright.game.map.world
import com.playroadwright.game.study.NotePlaces
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.MapArtwork
import com.playroadwright.paper
import uniffi.roadwright_native.RoadNote

// The labels on new roads, above the map and below the controls. Touches
// go to the map underneath. Text grows with the font of the phone as far
// as the bars do, so the map stays in sight. The map view makes it in code,
// so it needs none of the constructors that a layout file asks for.
@SuppressLint("ViewConstructor")
class NoteBubblesView(context: Context) : View(context) {
    // A label with its words laid out, `width` by `height` points.
    private class Bubble(val note: RoadNote, val words: StaticLayout) {
        val width = words.width + 18.0
        val height = words.height + 8.0
    }

    private val density = resources.displayMetrics.density
    private val scale = minOf(resources.configuration.fontScale, BAR_FONT_SCALE)
    private val text = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        color = MapArtwork.OUTLINE
        textSize = 12 * scale
        typeface = Typeface.create(Typeface.DEFAULT, 500, false)
        isSubpixelText = true
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 1.5f
        color = MapArtwork.OUTLINE
    }
    private val card = RectF()
    private val tail = Path()
    private var bubbles = emptyList<Bubble>()
    // Those that find room, with the place of each on the view in points.
    private var shown = emptyList<Pair<Bubble, Bounds>>()

    // The words that show, and where.
    val said: List<Pair<String, Bounds>> get() = shown.map { (bubble, box) -> bubble.note.text to box }

    // Show the notes that find room. `taken` are the places of the
    // controls, in points, and `covers` tells whether a place on the map,
    // in metres, has a building.
    fun update(notes: List<RoadNote>, most: Int?, camera: Camera, taken: List<Bounds>, covers: (Bounds) -> Boolean) {
        val wide = width / density.toDouble()
        val high = height / density.toDouble()
        if (notes.isEmpty() || wide <= 0) {
            if (shown.isNotEmpty()) invalidate()
            bubbles = emptyList()
            shown = emptyList()
            return
        }
        if (bubbles.map { it.note } != notes) {
            val old = bubbles.associateBy { it.note.text }
            val room = minOf(wide - 16, 208.0 * scale) - 18
            bubbles = notes.map { Bubble(it, old[it.text]?.words ?: lay(it.text, text, room, Layout.Alignment.ALIGN_CENTER)) }
        }
        val center = Point(wide / 2, high / 2)
        val boxes = bubbles.map {
            NotePlaces.box(camera.screen(Point(it.note.x.toDouble(), it.note.y.toDouble()), center), it.width, it.height)
        }
        val free = NotePlaces.shown(boxes, Bounds(0.0, 0.0, wide, high), taken, most) { box ->
            val low = camera.world(Point(box.minX, box.minY), center)
            val far = camera.world(Point(box.maxX, box.maxY), center)
            covers(Bounds(low.x, low.y, far.x, far.y))
        }
        val next = bubbles.indices.filter(free::get).map { bubbles[it] to boxes[it] }
        if (next == shown) return
        shown = next
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        canvas.scale(density, density)
        for ((bubble, box) in shown) {
            val alpha = bubble.note.opacity
            canvas.withTranslation(box.minX.toFloat(), box.minY.toFloat()) { draw(this, bubble, alpha) }
        }
    }

    private fun draw(canvas: Canvas, bubble: Bubble, alpha: Float) {
        val wide = bubble.width.toFloat()
        val high = bubble.height.toFloat()
        val ink = (255 * alpha).toInt()
        tail.rewind()
        tail.moveTo(wide / 2 - 5, high - 1)
        tail.lineTo(wide / 2, high + TAIL)
        tail.lineTo(wide / 2 + 5, high - 1)
        tail.close()
        fill.color = MapArtwork.OUTLINE
        fill.alpha = ink
        canvas.drawPath(tail, fill)
        card.set(0.75f, 0.75f, wide - 0.75f, high - 0.75f)
        fill.color = paper.toArgb()
        fill.alpha = (235 * alpha).toInt()
        canvas.drawRoundRect(card, 8f, 8f, fill)
        edge.alpha = ink
        canvas.drawRoundRect(card, 8f, 8f, edge)
        text.alpha = ink
        canvas.withTranslation(9f, 4f) { bubble.words.draw(this) }
    }

    private companion object {
        const val TAIL = 6f
    }
}
