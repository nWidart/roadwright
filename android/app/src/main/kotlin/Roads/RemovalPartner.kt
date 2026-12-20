package com.playroadwright

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import com.playroadwright.game.Camera
import com.playroadwright.game.Point
import com.playroadwright.game.RoadRemovalTool
import com.playroadwright.game.Session
import uniffi.roadwright_native.BuildingTarget
import uniffi.roadwright_native.RoadRemoval

// The app's half of the bulldozer. It marks in red the building or the
// piece of road that would go. In the bar, Remove confirms it and Cancel
// drops it.
class RemovalPartner(private val tool: RoadRemovalTool) : ToolPartner {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.BUTT
        strokeJoin = Paint.Join.ROUND
    }
    private var building: BuildingTarget? = null
    private var shown: RoadRemoval? = null
    private var path: Path? = null

    override fun read() {
        building = tool.selection ?: tool.plotPreview
        val next = tool.removal ?: tool.preview
        if (next !== shown) path = next?.line?.toFloatArray()?.path()
        shown = next
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        building?.let {
            art.building(canvas, it.plot, zoom, MapArtwork.REMOVING)
            return
        }
        val road = shown ?: return
        val path = path ?: return
        val size = maxOf(road.width, 5 / zoom)
        line.color = android.graphics.Color.WHITE
        line.strokeWidth = size + 4 / zoom
        canvas.drawPath(path, line)
        line.color = RED
        line.strokeWidth = size
        canvas.drawPath(path, line)
    }

    // The magnifier keeps clear of the piece under the finger.
    override fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> {
        val road = tool.preview ?: return emptyList()
        return listOf(road.line.onScreen(camera, center))
    }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        if (!tool.canGoBack) {
            RoadMenuButton("Bulldoze", session, sheets)
            Spacer(Modifier.weight(1f))
            DoneButton(session)
            return
        }
        Spacer(Modifier.weight(1f))
        val building = tool.selection != null
        RoadPill(
            "Remove", removalRed, Color.White, if (building) "Confirm building removal" else "Confirm road removal",
            if (building) tool::removeSelected else tool::removeSelectedRoad)
    }

    // With something selected, the tool's own button drops it, as on iOS.
    @Composable
    override fun RowScope.Navigation(session: Session, sheets: Sheets) {
        BackButton(session, if (tool.canGoBack) ({ ToolLabel("Cancel", Glyph.CLOSE) }) else null)
        LabelledHistoryButtons(session)
    }

    private companion object {
        val RED = paint(0xd13029, 0.92f)
    }
}
