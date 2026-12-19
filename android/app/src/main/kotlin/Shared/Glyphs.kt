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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

// The small pictures of the bars, drawn in a box of 24 by 24, in the
// spirit of the iOS symbols. The app ships no icon font.
enum class Glyph(val draw: DrawScope.(Color) -> Unit) {
    UNDO({ line(it, arrow(flip = false)) }),
    REDO({ line(it, arrow(flip = true)) }),
    CLOSE({ line(it, Path().apply { moveTo(6f, 6f); lineTo(18f, 18f); moveTo(18f, 6f); lineTo(6f, 18f) }) }),
    BACK({ line(it, Path().apply { moveTo(15f, 5f); lineTo(8f, 12f); lineTo(15f, 19f) }) }),
    MORE({ line(it, Path().apply { moveTo(7f, 15f); lineTo(12f, 10f); lineTo(17f, 15f) }) }),
    ROAD({
        line(it, Path().apply { moveTo(7f, 3f); lineTo(4f, 21f); moveTo(17f, 3f); lineTo(20f, 21f) })
        line(it, Path().apply { moveTo(12f, 4f); lineTo(12f, 8f); moveTo(12f, 11f); lineTo(12f, 14f); moveTo(12f, 17f); lineTo(12f, 21f) })
    });

    private companion object {
        // A curved arrow, as on the Undo and Redo buttons of iOS.
        fun arrow(flip: Boolean) = Path().apply {
            fun x(value: Float) = if (flip) 24 - value else value
            moveTo(x(9f), 4f)
            lineTo(x(4f), 9f)
            lineTo(x(9f), 14f)
            moveTo(x(4f), 9f)
            lineTo(x(14f), 9f)
            cubicTo(x(18f), 9f, x(20f), 12f, x(20f), 15f)
            cubicTo(x(20f), 18f, x(18f), 20f, x(14f), 20f)
            lineTo(x(11f), 20f)
        }

        fun DrawScope.line(colour: Color, path: Path) {
            scale(size.width / 24, size.height / 24, Offset.Zero) {
                drawPath(path, colour, style = Stroke(2.4f, cap = StrokeCap.Round, join = StrokeJoin.Round))
            }
        }
    }
}

@Composable
fun GlyphImage(glyph: Glyph, modifier: Modifier = Modifier, size: Dp = 20.dp, colour: Color = ink) {
    Canvas(modifier.size(size)) { glyph.draw(this, colour) }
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
