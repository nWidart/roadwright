package com.playroadwright

import android.graphics.Canvas
import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import com.playroadwright.game.Camera
import com.playroadwright.game.Point
import com.playroadwright.game.Session
import com.playroadwright.game.Tool

// The app's half of a tool: what it draws over the map and what it puts
// in the tool bar. The tool itself lives in `game`. Use it from the main
// thread.
interface ToolPartner {
    // Read what the tool shows. The map calls this where Compose watches
    // what it reads, so a change in the tool draws the scene again.
    fun read() {}

    // Draw over the map and the still traffic, in metres. The magnifier
    // calls this too, at its own zoom.
    fun draw(canvas: Canvas, shapes: MapShapes, zoom: Float) {}

    // Lines on the screen, in points, that the magnifier keeps clear of.
    fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> = emptyList()

    // The tool bar after Back, Undo and Redo: what the tool draws with, and
    // Done or the tool's own button.
    @Composable
    fun RowScope.Actions(session: Session, sheets: Sheets)
}

// A button of the play bar, and the partner for the tools it opens.
// `partner` answers null for a tool that is not its own.
class ToolEntry(
    val title: String,
    val glyph: Glyph,
    val open: (Session, Sheets) -> Unit,
    val partner: (Tool) -> ToolPartner?,
)

private var lastPartner: Pair<Tool, ToolPartner>? = null

// The partner of a tool, made once for each tool that opens.
fun partnerOf(tool: Tool): ToolPartner {
    lastPartner?.let { (known, partner) -> if (known === tool) return partner }
    val partner = tools.firstNotNullOfOrNull { it.partner(tool) } ?: error("Tools.kt has no partner for $tool")
    lastPartner = tool to partner
    return partner
}
