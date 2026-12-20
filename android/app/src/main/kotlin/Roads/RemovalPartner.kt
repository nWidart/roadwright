package com.playroadwright

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.Camera
import com.playroadwright.game.Cue
import com.playroadwright.game.Point
import com.playroadwright.game.RoadRemovalTool
import com.playroadwright.game.Session
import uniffi.roadwright_native.RoadRemoval

// The app's half of the bulldozer. It marks in red the piece of road that
// would go. In the bar, Remove confirms it and Cancel drops it.
class RemovalPartner(private val tool: RoadRemovalTool) : ToolPartner {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.BUTT
        strokeJoin = Paint.Join.ROUND
    }
    private var shown: RoadRemoval? = null
    private var path: Path? = null

    override fun read() {
        val next = tool.removal ?: tool.preview
        if (next !== shown) path = next?.line?.toFloatArray()?.path()
        shown = next
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, zoom: Float) {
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
        return listOf((0 until road.line.size - 1 step 2).map {
            Point(
                center.x + (road.line[it] - camera.x) * camera.zoom,
                center.y + (road.line[it + 1] - camera.y) * camera.zoom)
        })
    }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        if (tool.removal != null) {
            BasicText(
                "Cancel",
                Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) {
                    session.cue(Cue.CLOSE)
                    session.back()
                }.padding(horizontal = 10.dp, vertical = 12.dp),
                style = heading.copy(fontSize = 14.sp))
        } else {
            RoadMenuButton("Bulldoze", session, sheets)
        }
        Spacer(Modifier.weight(1f))
        if (tool.removal != null) {
            BasicText(
                "Remove",
                Modifier.defaultMinSize(minHeight = 44.dp).background(removalRed, CircleShape)
                    .clickable(role = Role.Button, onClick = tool::remove)
                    .clearAndSetSemantics { contentDescription = "Confirm road removal" }
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                style = heading.copy(fontSize = 14.sp, color = Color.White))
        } else {
            DoneButton(session)
        }
    }

    private companion object {
        val RED = paint(0xd13029, 0.92f)
    }
}
