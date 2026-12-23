package com.playroadwright.roads.clipboard

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import com.playroadwright.BackButton
import com.playroadwright.ToolEntry
import com.playroadwright.ToolPartner
import com.playroadwright.game.Session
import com.playroadwright.game.map.Point
import com.playroadwright.game.roads.clipboard.ClipboardTool
import com.playroadwright.game.tools.Tool
import com.playroadwright.layouts.LayoutMap
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.paint
import com.playroadwright.plans.PlanLayer
import com.playroadwright.shared.LabelledHistoryButtons
import com.playroadwright.shared.Sheets
import uniffi.roadwright_native.ClipboardPreview

// The clipboard opens from the road catalogue's Copy area card, so it has
// no button of its own.
val clipboard = ToolEntry(partner = { (it as? ClipboardTool)?.let { tool -> ClipboardPartner(tool) } })

// The app's half of the clipboard. It draws in metres: the box, the first
// corner of a box tapped out in two taps, and the roads and buildings of
// the preview in blue while it selects. While it pastes they are green
// where the copy fits and red where it does not. Ported from the iOS
// ClipboardMap.
class ClipboardPartner(private val tool: ClipboardTool) : ToolPartner {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val box = RectF()
    private var boxed = false
    private var first: Point? = null
    private var pasting = false
    private var preview: ClipboardPreview? = null
    private val planned = PlanLayer()
    // The roads of the preview, made once for each preview, and drawn as
    // the layouts draw theirs.
    private val map = LayoutMap()
    private var roads: LayoutMap.Roads? = null

    override fun read() {
        val selection = tool.selection
        boxed = selection != null
        selection?.let { box.set(it.minX.toFloat(), it.minY.toFloat(), it.maxX.toFloat(), it.maxY.toFloat()) }
        first = tool.first
        pasting = tool.pasting
        val draft = tool.preview
        // A paste shows its roads as they will look.
        planned.show(draft?.finished)
        if (draft !== preview) roads = draft?.takeIf { it.finished == null }?.let { LayoutMap.Roads(it.roads) }
        preview = draft
    }

    // The filters under the line above the bar need room while it selects.
    override val lensRoom: Double get() = if (pasting) 110.0 else 154.0

    override fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        val colour = if (pasting) (if (preview?.allowed == true) GREEN else RED) else BLUE
        if (boxed) {
            fill.color = paint(colour, 0.16f)
            canvas.drawRect(box, fill)
            stroke(canvas, box, MapArtwork.OUTLINE, 4 / zoom)
            stroke(canvas, box, Color.WHITE, 2 / zoom)
        }
        planned.draw(canvas, shapes, art, zoom)
        preview?.let { draft ->
            roads?.let { map.ramps(canvas, it, zoom, paint(colour), art = art) }
            for (plot in draft.plots) art.building(canvas, plot, zoom, colour)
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

    private fun stroke(canvas: Canvas, edge: RectF, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawRect(edge, line)
    }

    @Composable
    override fun Feedback(tool: Tool) = ClipboardHint(this.tool)

    // While a cut or paste waits, the whole bar is off, as iOS has it.
    // Undo, Redo and the actions already wait; Back waits with them.
    @Composable
    override fun RowScope.Navigation(session: Session, sheets: Sheets) {
        BackButton(session, enabled = !tool.busy)
        LabelledHistoryButtons(session)
    }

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
