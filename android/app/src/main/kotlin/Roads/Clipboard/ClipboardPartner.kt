package com.playroadwright

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import androidx.core.graphics.withTranslation
import com.playroadwright.game.ClipboardTool
import com.playroadwright.game.Point
import com.playroadwright.game.RoadArrow
import com.playroadwright.game.Session
import com.playroadwright.game.Tool
import uniffi.roadwright_native.ClipboardPreview
import uniffi.roadwright_native.Plot

// The clipboard opens from the road catalogue's Copy area card, so it has
// no button of its own.
val clipboard = ToolEntry(partner = { (it as? ClipboardTool)?.let { tool -> ClipboardPartner(tool, lots) } })

// The app's half of the clipboard. It draws in metres: the box, the first
// corner of a box tapped out in two taps, and the roads and buildings of
// the preview in blue while it selects. While it pastes they are green
// where the copy fits and red where it does not. Ported from the iOS
// ClipboardMap.
class ClipboardPartner(private val tool: ClipboardTool, lots: LotArt) : ToolPartner {
    private val art = MapArtwork(lots)
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rect = RectF()
    private var selection: RectF? = null
    private var first: Point? = null
    private var pasting = false
    private var preview: ClipboardPreview? = null
    // One road of the preview, made once for each preview.
    private class Ghost(val path: Path, val width: Float, val raised: Boolean, val arrow: RoadArrow?)
    private var ghosts = emptyList<Ghost>()

    override fun read() {
        selection = tool.selection?.let { RectF(it.minX.toFloat(), it.minY.toFloat(), it.maxX.toFloat(), it.maxY.toFloat()) }
        first = tool.first
        pasting = tool.pasting
        val draft = tool.preview
        if (draft !== preview) {
            ghosts = draft?.roads.orEmpty().map {
                val points = it.points.toFloatArray()
                Ghost(points.path(), it.width, it.raised, if (it.oneWay) RoadArrow.of(points) else null)
            }
        }
        preview = draft
    }

    // The filters under the line above the bar need room while it selects.
    override val lensRoom: Double get() = if (pasting) 110.0 else 154.0

    override fun draw(canvas: Canvas, shapes: MapShapes, zoom: Float) {
        val colour = if (pasting) (if (preview?.allowed == true) GREEN else RED) else BLUE
        selection?.let { box ->
            fill.color = paint(colour, 0.16f)
            canvas.drawRect(box, fill)
            stroke(canvas, box, MapArtwork.OUTLINE, 4 / zoom)
            stroke(canvas, box, Color.WHITE, 2 / zoom)
        }
        preview?.let { draft ->
            roads(canvas, zoom, paint(colour))
            for (plot in draft.plots) building(canvas, plot, zoom, colour)
        }
        first?.let { corner ->
            val x = corner.x.toFloat()
            val y = corner.y.toFloat()
            fill.color = paint(YELLOW)
            canvas.drawCircle(x, y, 6 / zoom, fill)
            line.color = MapArtwork.OUTLINE
            line.strokeWidth = 2 / zoom
            canvas.drawCircle(x, y, 6 / zoom, line)
        }
    }

    // Ground roads first, then raised ones over them, each with a dark
    // edge under its colour and the arrows of one-way roads on top.
    private fun roads(canvas: Canvas, zoom: Float, colour: Int) {
        for (raised in listOf(false, true)) {
            val layer = ghosts.filter { it.raised == raised }
            for (outline in listOf(true, false)) {
                line.color = if (outline) MapArtwork.OUTLINE else colour
                for (road in layer) {
                    line.strokeWidth = maxOf(road.width, 1.6f / zoom) + if (outline) 2 / zoom else 0f
                    canvas.drawPath(road.path, line)
                }
            }
            for (road in layer) road.arrow?.let { art.direction(canvas, it, zoom) }
        }
    }

    // The roof of the building with its lot in the colour of the preview.
    private fun building(canvas: Canvas, plot: Plot, zoom: Float, colour: Int) {
        art.building(canvas, plot, FULL_ART)
        canvas.withTranslation(plot.x, plot.y) {
            // Catalogue art faces down, while a facing angle of zero points right.
            rotate(Math.toDegrees(plot.facing.toDouble()).toFloat() - 90)
            rect.set(-plot.width / 2, -plot.depth / 2, plot.width / 2, plot.depth / 2)
            fill.color = paint(colour, 0.22f)
            drawRect(rect, fill)
            stroke(this, rect, MapArtwork.OUTLINE, 4 / zoom)
            stroke(this, rect, paint(colour), 2.5f / zoom)
        }
    }

    private fun stroke(canvas: Canvas, box: RectF, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawRect(box, line)
    }

    @Composable
    override fun Feedback(tool: Tool) = ClipboardHint(this.tool)

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) = ClipboardActions(tool)

    // Colours as 0xRRGGBB.
    private companion object {
        const val BLUE = 0x56b9ff
        const val GREEN = 0x44dbad
        const val RED = 0xf24b44
        const val YELLOW = 0xffda4f
    }
}
