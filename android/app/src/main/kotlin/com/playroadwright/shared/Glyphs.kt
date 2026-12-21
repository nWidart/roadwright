package com.playroadwright.shared

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.fontAboveNormal
import com.playroadwright.ink
import com.playroadwright.sun

// A small picture of the bars and sheets, as lines in a box of 24 by 24,
// in the spirit of the iOS symbols. The app ships no icon font. Each line
// is a run of x and y pairs. The glyphs every tool shares are below. A
// tool keeps its own beside it, in its own folder, as
// `val Glyph.Companion.ROAD` in Roads/RoadGlyphs.kt does.
class Glyph(vararg lines: FloatArray) {
    val path = Path().apply {
        for (line in lines) {
            moveTo(line[0], line[1])
            for (k in 2 until line.size step 2) lineTo(line[k], line[k + 1])
        }
    }

    companion object {
        val UNDO = Glyph(*arrow(flip = false))
        val REDO = Glyph(*arrow(flip = true))
        val CLOSE = Glyph(floatArrayOf(6f, 6f, 18f, 18f), floatArrayOf(18f, 6f, 6f, 18f))
        val BACK = Glyph(floatArrayOf(15f, 5f, 8f, 12f, 15f, 19f))
        val MORE = Glyph(floatArrayOf(7f, 15f, 12f, 10f, 17f, 15f))
        val CHECK = Glyph(floatArrayOf(5f, 12.5f, 10f, 17.5f, 19f, 7f))
        val UP = Glyph(floatArrayOf(12f, 20f, 12f, 4f), floatArrayOf(6f, 10f, 12f, 4f, 18f, 10f))
        val DOWN = Glyph(floatArrayOf(12f, 4f, 12f, 20f), floatArrayOf(6f, 14f, 12f, 20f, 18f, 14f))
        // A home: the Buildings button, the Homes tab and a letter's home.
        val HOUSE = Glyph(
            floatArrayOf(3.5f, 11.5f, 12f, 4f, 20.5f, 11.5f), floatArrayOf(6f, 10f, 6f, 20f, 18f, 20f, 18f, 10f),
            floatArrayOf(10f, 20f, 10f, 15f, 14f, 15f, 14f, 20f))
        // Remove or delete.
        val TRASH = Glyph(
            floatArrayOf(4f, 6.5f, 20f, 6.5f), floatArrayOf(9f, 6.5f, 9f, 3.5f, 15f, 3.5f, 15f, 6.5f),
            floatArrayOf(6f, 6.5f, 7f, 21f, 17f, 21f, 18f, 6.5f), floatArrayOf(10f, 10f, 10f, 17.5f),
            floatArrayOf(14f, 10f, 14f, 17.5f))
        // Show a place on the map, or fit the town on the screen.
        val SCOPE = Glyph(
            ring(12f, 12f, 6.5f), floatArrayOf(12f, 2.5f, 12f, 7f), floatArrayOf(12f, 17f, 12f, 21.5f),
            floatArrayOf(2.5f, 12f, 7f, 12f), floatArrayOf(17f, 12f, 21.5f, 12f))
    }
}

// A ring of short steps round a middle, as a line of x and y pairs.
internal fun ring(x: Float, y: Float, radius: Float): FloatArray {
    val ring = FloatArray(2 * 25)
    for (k in 0..24) {
        val angle = 2 * Math.PI * k / 24
        ring[2 * k] = x + radius * kotlin.math.cos(angle).toFloat()
        ring[2 * k + 1] = y + radius * kotlin.math.sin(angle).toFloat()
    }
    return ring
}

// A curved arrow, as on the Undo and Redo buttons of iOS, in short steps.
private fun arrow(flip: Boolean): Array<FloatArray> {
    fun x(value: Float) = if (flip) 24 - value else value
    val curve = FloatArray(2 * 13)
    for (k in 0..12) {
        // A half circle from the top of the bow round to its foot.
        val angle = Math.PI * (k / 12.0 - 0.5)
        curve[2 * k] = x(14f + 5.5f * kotlin.math.cos(angle).toFloat())
        curve[2 * k + 1] = 14.5f + 5.5f * kotlin.math.sin(angle).toFloat()
    }
    return arrayOf(
        floatArrayOf(x(9f), 4f, x(4f), 9f, x(9f), 14f),
        floatArrayOf(x(4f), 9f, x(14f), 9f),
        curve,
        floatArrayOf(x(14f), 20f, x(10f), 20f),
    )
}

// Draw a glyph in a square of `box` with its corner at `corner`.
fun DrawScope.drawGlyph(glyph: Glyph, colour: Color, corner: Offset = Offset.Zero, box: Float = size.minDimension) {
    translate(corner.x, corner.y) {
        scale(box / 24, box / 24, Offset.Zero) {
            drawPath(glyph.path, colour, style = Stroke(2.4f, cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
    }
}

@Composable
fun GlyphImage(glyph: Glyph, modifier: Modifier = Modifier, size: Dp = 20.dp, colour: Color = ink) {
    Canvas(modifier.size(size)) { drawGlyph(glyph, colour) }
}

// A picture over a short name, as in the iOS bars. The selected one sits
// on yellow. A name with too little room shrinks to fit: to 75% at most at
// the normal font, as iOS's ToolCaption does, and to 65% past it, so the
// play bar still fits a narrow phone at the largest font and display size.
// Each name shrinks on its own, so the names in one row can end up at
// different sizes.
@Composable
fun ToolLabel(title: String, glyph: Glyph, modifier: Modifier = Modifier, selected: Boolean = false) {
    Column(
        modifier.defaultMinSize(minWidth = 48.dp, minHeight = 48.dp)
            .background(if (selected) sun else Color.Transparent, RoundedCornerShape(14.dp)),
        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        GlyphImage(glyph, Modifier.height(23.dp))
        BasicText(title, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 1,
            autoSize = if (fontAboveNormal()) LARGE_LABEL_SIZE else LABEL_SIZE)
    }
}

private val LABEL_SIZE = TextAutoSize.StepBased(minFontSize = caption.fontSize * 0.75f, maxFontSize = caption.fontSize)
private val LARGE_LABEL_SIZE = TextAutoSize.StepBased(minFontSize = caption.fontSize * 0.65f, maxFontSize = caption.fontSize)
