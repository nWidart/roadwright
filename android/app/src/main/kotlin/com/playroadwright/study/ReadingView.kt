package com.playroadwright.study

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroupOverlay
import androidx.compose.ui.graphics.toArgb
import androidx.core.graphics.withTranslation
import com.playroadwright.BAR_FONT_SCALE
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.study.ReadingPlace
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.paint
import com.playroadwright.paper
import kotlin.math.ceil
import uniffi.roadwright_native.MapReading
import uniffi.roadwright_native.ReadingKind
import uniffi.roadwright_native.ReadingTone

// What is under a finger that rests on the map: an outline around it, and a
// card beside the finger. The bars and the key of a layer lie over the map.
// A big card on a low screen may have to cover them, so it is drawn over
// the whole window. Touches go to the map underneath. Text grows with the
// font of the phone as far as the bars do. The map view makes it in code,
// so it needs none of the constructors that a layout file asks for.
@SuppressLint("ViewConstructor")
class ReadingView(context: Context) : View(context) {
    private val density = resources.displayMetrics.density
    private val scale = minOf(resources.configuration.fontScale, BAR_FONT_SCALE)
    private val title = text(15f, bold = true)
    private val detail = text(13f, bold = false)
    private val status = text(13f, bold = true)
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val card = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = paper.toArgb()
        setShadowLayer(3f, 0f, 3f, paint(0x2b3350, 0.5f))
    }
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeJoin = Paint.Join.ROUND
        strokeCap = Paint.Cap.ROUND
    }
    private var reading: MapReading? = null
    private var camera: Camera? = null
    private var parts = emptyList<StaticLayout>()
    private val outline = Path()
    private val box = RectF()

    // The card itself, over the window.
    private val top = object : View(context) {
        override fun onDraw(canvas: Canvas) = drawCard(canvas)
    }
    private var under: ViewGroupOverlay? = null

    // Where the card is, in points. Null without one.
    var place: Bounds? = null
        private set

    private fun text(size: Float, bold: Boolean) = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        color = MapArtwork.OUTLINE
        textSize = size * scale
        typeface = if (bold) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
        isSubpixelText = true
    }

    // Show what `finger` reads, or nothing. `clear` is the part of the
    // screen between the bars and `whole` all of it but its edges.
    fun update(next: MapReading?, finger: Point?, view: Camera, clear: Bounds, whole: Bounds) {
        if (next == null || finger == null || width == 0) {
            if (reading != null) redraw()
            reading = null
            place = null
            return
        }
        if (next != reading) lay(next)
        else if (view == camera) return
        reading = next
        camera = view
        trace(next, view)
        val wide = parts.withIndex().maxOf { (i, part) -> part.width + indent(i) } + 20.0
        val high = parts.sumOf { it.height } + 2.0 * (parts.size - 1) + 15
        // A path of nothing has no place on the screen.
        outline.computeBounds(box, true)
        val target = if (outline.isEmpty) null else
            Bounds(box.left.toDouble(), box.top.toDouble(), box.right.toDouble(), box.bottom.toDouble())
        place = ReadingPlace.frame(wide, high, finger, target, clear.inset(8.0, 8.0), whole)
        redraw()
    }

    private fun redraw() {
        invalidate()
        top.invalidate()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        under = (rootView as? ViewGroup)?.overlay?.also { it.add(top) }
    }

    override fun onDetachedFromWindow() {
        under?.remove(top)
        under = null
        super.onDetachedFromWindow()
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        val (x, y) = IntArray(2).also(::getLocationInWindow)
        this.top.layout(x, y, x + width, y + height)
    }

    private fun lay(next: MapReading) {
        val room = width / density - 16.0
        val most = minOf(room, (if (next.kind == ReadingKind.STOP) 292.0 else 240.0) * scale) - 20
        fun part(words: String, paint: TextPaint, room: Double): StaticLayout {
            val wide = minOf(room.toInt(), ceil(Layout.getDesiredWidth(words, paint)).toInt())
            return StaticLayout.Builder.obtain(words, 0, words.length, paint, wide).build()
        }
        dotted = next.status.isNotEmpty()
        parts = buildList {
            add(part(next.title, title, most))
            if (next.detail.isNotEmpty()) add(part(next.detail, detail, most))
            if (dotted) add(part(next.status, status, most - DOT_ROOM))
        }
    }

    // The status comes last, after a dot in the colour of its tone.
    private var dotted = false

    private fun indent(i: Int) = if (dotted && i == parts.lastIndex) DOT_ROOM else 0f

    // The outline of what the finger points at, in points.
    private fun trace(next: MapReading, view: Camera) {
        outline.rewind()
        val middleX = width / density / 2
        val middleY = height / density / 2
        val points = next.line
        for (i in 0 until points.size / 2) {
            val x = ((points[2 * i] - view.x) * view.zoom).toFloat() + middleX
            val y = ((points[2 * i + 1] - view.y) * view.zoom).toFloat() + middleY
            when {
                next.kind == ReadingKind.JUNCTION -> {
                    outline.addCircle(x, y, maxOf(9f, (next.width / 2 * view.zoom).toFloat()), Path.Direction.CW)
                    return
                }
                i == 0 -> outline.moveTo(x, y)
                else -> outline.lineTo(x, y)
            }
        }
        if (next.kind != ReadingKind.ROAD && !outline.isEmpty) outline.close()
    }

    override fun onDraw(canvas: Canvas) {
        val reading = reading ?: return
        canvas.scale(density, density)
        if (reading.kind == ReadingKind.ROAD) {
            stroke(canvas, paint(ROAD, 0.32f), (reading.width * camera!!.zoom).toFloat() + 3)
        } else {
            stroke(canvas, MapArtwork.OUTLINE, 4f)
            stroke(canvas, Color.WHITE, 2f)
        }
    }

    private fun drawCard(canvas: Canvas) {
        val reading = reading ?: return
        val place = place ?: return
        canvas.scale(density, density)
        canvas.withTranslation(place.minX.toFloat(), place.minY.toFloat()) {
            drawRoundRect(0f, 0f, place.width.toFloat(), place.height.toFloat(), 11f, 11f, card)
            var y = 7f
            for ((i, part) in parts.withIndex()) {
                val indent = indent(i)
                if (indent > 0) dot(this, y + part.height / 2f, reading.tone)
                withTranslation(10 + indent, y) { part.draw(this) }
                y += part.height + 2
            }
        }
    }

    private fun stroke(canvas: Canvas, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawPath(outline, line)
    }

    private fun dot(canvas: Canvas, y: Float, tone: ReadingTone) {
        fill.color = paint(
            when (tone) {
                ReadingTone.GOOD -> 0x51cf66
                ReadingTone.WARN -> 0xffd94d
                ReadingTone.BAD -> 0xff665e
                ReadingTone.NEUTRAL -> 0xa4d5ff
            })
        canvas.drawCircle(14f, y, 4f, fill)
        line.color = MapArtwork.OUTLINE
        line.strokeWidth = 1.5f
        canvas.drawCircle(14f, y, 3.25f, line)
    }

    private companion object {
        const val DOT_ROOM = 14f
        const val ROAD = 0x429aff
    }
}
