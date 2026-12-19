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

    // How many points the magnifier keeps free above the bottom of the
    // safe area, for the tool bar and the line above it. Null shows no
    // magnifier, as for the iOS interchanges. iOS keeps 154 for the
    // clipboard while it selects, and 24 more for an allowed building site.
    val lensRoom: Double? get() = 110.0

    // What shows above the tool bar. The line of words of the tool's hint
    // by default. The iOS bus and clipboard tools show more.
    @Composable
    fun Feedback(tool: Tool) {
        ToolHint(tool)
    }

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

// The partner of the open tool, made once for each tool that opens. The
// model keeps it, so nothing holds a closed town once the model is gone.
class Partners {
    private var last: Pair<Tool, ToolPartner>? = null

    fun of(tool: Tool): ToolPartner {
        last?.let { (known, partner) -> if (known === tool) return partner }
        val partner = tools.firstNotNullOfOrNull { it.partner(tool) } ?: error("Tools.kt has no partner for $tool")
        last = tool to partner
        return partner
    }
}
