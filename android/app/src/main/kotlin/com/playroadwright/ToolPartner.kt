package com.playroadwright

import android.graphics.Canvas
import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import com.playroadwright.game.Session
import com.playroadwright.game.map.Point
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.tools.Tool
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.LabelledHistoryButtons
import com.playroadwright.shared.Sheets

// The app's half of a tool: what it draws over the map and what it puts
// in the tool bar. The tool itself lives in `game`. Use it from the main
// thread.
interface ToolPartner {
    // Read what the tool shows. The map calls this where Compose watches
    // what it reads, so a change in the tool draws the scene again.
    fun read() {}

    // The same, for a tool that draws other things while a map layer is
    // open.
    fun read(layer: MapLayer?) = read()

    // Draw over the map and the traffic, in metres. The magnifier
    // calls this too, at its own zoom. `art` paints buildings and arrows
    // as the map does.
    fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {}

    // Lines on the screen, in points, that the magnifier keeps clear of.
    fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> = emptyList()

    // How many points the magnifier keeps free above the bottom of the
    // safe area, for the tool bar and the line above it. Null shows no
    // magnifier, as for the iOS interchanges. iOS keeps 154 for the
    // clipboard while it selects, and 24 more for an allowed building site.
    val lensRoom: Double? get() = 110.0

    // What shows above the tool bar. The line of words of the tool's hint
    // by default. The iOS bus and clipboard tools show more. As on iOS, a
    // stroke may end over words. Mark a part that takes touches, such as
    // a button, with `Modifier.covering(LocalCovers.current)`, so a
    // stroke that ends there builds nothing.
    @Composable
    fun Feedback(tool: Tool) {
        ToolHint(tool)
    }

    // The start of the tool bar: Back or Close, then Undo and Redo. The
    // iOS bus tool shows Cancel and its own Undo and Redo there while it
    // edits a line.
    @Composable
    fun RowScope.Navigation(session: Session, sheets: Sheets) {
        BackButton(session)
        LabelledHistoryButtons(session)
    }

    // The rest of the tool bar: what the tool draws with, and Done or the
    // tool's own button.
    @Composable
    fun RowScope.Actions(session: Session, sheets: Sheets)
}

// The partner for the tools of one kind, and the button of the play bar
// that opens them. `partner` answers null for a tool that is not its
// own. A tool with no `button` opens from somewhere else, such as a tab
// of a catalogue or the menu, as the iOS layouts, clipboard and district
// planner do.
class ToolEntry(
    val partner: (Tool) -> ToolPartner?,
    val button: ToolButton? = null,
)

// A button of the play bar.
class ToolButton(
    val title: String,
    val glyph: Glyph,
    val open: (Session, Sheets) -> Unit,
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
