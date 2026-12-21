package com.playroadwright.letters

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.view.View
import androidx.compose.ui.graphics.toArgb
import androidx.core.graphics.withSave
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.letters.LetterMark
import com.playroadwright.game.letters.selectedLetter
import com.playroadwright.game.map.Point
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.paint
import com.playroadwright.paper
import com.playroadwright.sun

// The red of a thank-you heart, on the map and on its card.
const val HEART = 0xd73558

// The envelopes of open letters and the hearts of thanks, over the moving
// traffic. Touches go to the map underneath, which hits the pins itself.
// The map view makes it in code, so it needs none of the constructors
// that a layout file asks for.
@SuppressLint("ViewConstructor")
class LetterPinsView(context: Context, private val inspection: Inspection) : View(context) {
    private data class Pin(
        val tip: Point,
        val heart: Boolean,
        val selected: Boolean,
        val opacity: Float,
        val payout: String?,
    )

    private val density = resources.displayMetrics.density
    private var pins = emptyList<Pin>()
    private var camera = Camera(0.0, 0.0, 1.0)
    private var center = Point(0.0, 0.0)
    // Draws again once a payout has shown for long enough.
    private val expiry = Runnable { update(camera, center) }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 2f
        color = MapArtwork.OUTLINE
    }
    private val flap = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 1.5f
        color = PAPER
    }
    private val label = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        textSize = 14f
        typeface = Typeface.DEFAULT_BOLD
        textAlign = Paint.Align.CENTER
    }
    private val labelMetrics = label.fontMetrics
    private val shape = Path()
    private val box = RectF()
    private val inner = RectF()

    // Place the pins for this camera. `center` is the middle of the view,
    // in points.
    fun update(camera: Camera, center: Point) {
        this.camera = camera
        this.center = center
        val mail = inspection.letters
        val now = Playback.now()
        val selected = inspection.selectedLetter?.writer
        // With animations off, a heart does not fade.
        val fades = ValueAnimator.areAnimatorsEnabled()
        val next = mail.marks.map { mark ->
            val tip = mark.tip(camera, center)
            when (mark) {
                is LetterMark.Envelope -> Pin(tip, false, mark.letter.writer == selected, 1f, null)
                is LetterMark.Heart -> {
                    val heart = mark.heart
                    val show = heart.paid > 0u && (mail.fresh[heart.at]?.let { it > now } ?: false)
                    Pin(
                        tip, true, false, if (fades) minOf(1f, heart.left * 5) else 1f,
                        if (show) dollars(heart.paid.toInt()) else null)
                }
            }
        }
        removeCallbacks(expiry)
        mail.fresh.values.filter { it > now }.minOrNull()?.let { end ->
            postDelayed(expiry, (end - now).inWholeMilliseconds + 1)
        }
        if (pins == next) return
        pins = next
        invalidate()
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(expiry)
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        canvas.scale(density, density)
        for (pin in pins) canvas.withSave {
            translate(pin.tip.x.toFloat(), pin.tip.y.toFloat())
            val alpha = (pin.opacity * 255).toInt()
            val size = if (pin.heart) 26f else 32f
            box.set(-size / 2, -size - 7, size / 2, -7f)
            shape.rewind()
            shape.moveTo(-6f, -10f)
            shape.lineTo(0f, 0f)
            shape.lineTo(6f, -10f)
            shape.close()
            fill.color = MapArtwork.OUTLINE
            fill.alpha = alpha
            drawPath(shape, fill)
            val corner = if (pin.heart) size / 2 else 8f
            fill.color = if (pin.selected) SELECTED else PAPER
            fill.alpha = alpha
            drawRoundRect(box, corner, corner, fill)
            edge.alpha = alpha
            drawRoundRect(box, corner, corner, edge)
            if (pin.heart) heart(this, alpha) else envelope(this, alpha)
            val payout = pin.payout ?: return@withSave
            val width = label.measureText(payout)
            val bottom = box.top - 6
            val top = bottom - (labelMetrics.descent - labelMetrics.ascent)
            fill.color = MapArtwork.OUTLINE
            fill.alpha = 255
            drawRoundRect(-width / 2 - 6, top - 2, width / 2 + 6, bottom + 2, 8f, 8f, fill)
            drawText(payout, 0f, bottom - labelMetrics.descent, label)
        }
    }

    // A filled envelope with its flap, inside the pin's box.
    private fun envelope(canvas: Canvas, alpha: Int) {
        inner.set(box.left + 6, box.top + 8, box.right - 6, box.bottom - 8)
        fill.color = MapArtwork.OUTLINE
        fill.alpha = alpha
        canvas.drawRoundRect(inner, 2.5f, 2.5f, fill)
        shape.rewind()
        shape.moveTo(inner.left + 1.5f, inner.top + 1.5f)
        shape.lineTo(inner.centerX(), inner.centerY() + 1)
        shape.lineTo(inner.right - 1.5f, inner.top + 1.5f)
        flap.alpha = alpha
        canvas.drawPath(shape, flap)
    }

    // A filled heart, inside the pin's box.
    private fun heart(canvas: Canvas, alpha: Int) {
        val left = box.left + 6
        val top = box.top + 6
        val width = box.width() - 12
        val height = box.height() - 12
        val middle = left + width / 2
        val bottom = top + height * 0.92f
        shape.rewind()
        shape.moveTo(middle, bottom)
        shape.cubicTo(left - width * 0.1f, top + height * 0.55f, left + width * 0.05f, top - height * 0.1f, middle, top + height * 0.28f)
        shape.cubicTo(left + width * 0.95f, top - height * 0.1f, left + width * 1.1f, top + height * 0.55f, middle, bottom)
        shape.close()
        fill.color = paint(HEART)
        fill.alpha = alpha
        canvas.drawPath(shape, fill)
    }

    private companion object {
        val PAPER = paper.toArgb()
        val SELECTED = sun.toArgb()
    }
}
