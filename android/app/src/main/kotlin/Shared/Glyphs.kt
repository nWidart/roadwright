package com.playroadwright

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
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

// The small pictures of the bars and sheets, as lines in a box of 24 by
// 24, in the spirit of the iOS symbols. The app ships no icon font.
enum class Glyph(vararg points: FloatArray) {
    UNDO(*arrow(flip = false)),
    REDO(*arrow(flip = true)),
    CLOSE(floatArrayOf(6f, 6f, 18f, 18f), floatArrayOf(18f, 6f, 6f, 18f)),
    BACK(floatArrayOf(15f, 5f, 8f, 12f, 15f, 19f)),
    MORE(floatArrayOf(7f, 15f, 12f, 10f, 17f, 15f)),
    CHECK(floatArrayOf(5f, 12.5f, 10f, 17.5f, 19f, 7f)),
    UP(floatArrayOf(12f, 20f, 12f, 4f), floatArrayOf(6f, 10f, 12f, 4f, 18f, 10f)),
    DOWN(floatArrayOf(12f, 4f, 12f, 20f), floatArrayOf(6f, 14f, 12f, 20f, 18f, 14f)),
    TWO_WAY(
        floatArrayOf(8f, 20f, 8f, 4f), floatArrayOf(4f, 8f, 8f, 4f, 12f, 8f),
        floatArrayOf(16f, 4f, 16f, 20f), floatArrayOf(12f, 16f, 16f, 20f, 20f, 16f)),
    ROAD(
        floatArrayOf(7f, 3f, 4f, 21f), floatArrayOf(17f, 3f, 20f, 21f),
        floatArrayOf(12f, 4f, 12f, 7f), floatArrayOf(12f, 10.5f, 12f, 13.5f), floatArrayOf(12f, 17f, 12f, 20f));

    // Each line is a run of x and y pairs.
    val path = Path().apply {
        for (line in points) {
            moveTo(line[0], line[1])
            for (k in 2 until line.size step 2) lineTo(line[k], line[k + 1])
        }
    }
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
// on yellow.
@Composable
fun ToolLabel(title: String, glyph: Glyph, modifier: Modifier = Modifier, selected: Boolean = false) {
    Column(
        modifier.defaultMinSize(minWidth = 48.dp, minHeight = 48.dp)
            .background(if (selected) sun else Color.Transparent, RoundedCornerShape(14.dp)),
        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        GlyphImage(glyph, Modifier.height(23.dp))
        BasicText(title, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 1)
    }
}
