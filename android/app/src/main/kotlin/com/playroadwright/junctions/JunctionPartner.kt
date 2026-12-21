package com.playroadwright.junctions

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import com.playroadwright.DoneButton
import com.playroadwright.ToolButton
import com.playroadwright.ToolEntry
import com.playroadwright.ToolPartner
import com.playroadwright.game.Session
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.junctions.junctions
import com.playroadwright.layouts.NewLayoutsButton
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.shared.Sheets

// The junction tool in the play bar: Roads, Buildings, Junctions, as iOS
// orders the bar.
val junctions = ToolEntry(
    partner = { (it as? JunctionTool)?.let(::JunctionPartner) },
    button = ToolButton("Junctions", JunctionGlyphs.BRANCH) { session, _ -> session.junctions() },
)

// The app's half of the junction tool. It rings every junction on the
// map, white for the one picked, and shows the junction panel as a sheet
// while one is picked.
class JunctionPartner(private val tool: JunctionTool) : ToolPartner {
    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val clip = Rect()
    private var selected: UInt? = null
    // The panel this partner put in the sheet host, while it shows.
    private var sheet: (@Composable () -> Unit)? = null

    override fun read() {
        selected = tool.panel?.node ?: tool.hover
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        if (!canvas.getClipBounds(clip)) return
        val reach = 18 / zoom
        for (point in shapes.paths.snapshot.junctions) {
            if (point.x < clip.left - reach || point.x > clip.right + reach) continue
            if (point.y < clip.top - reach || point.y > clip.bottom + reach) continue
            val active = point.node == selected
            val radius = (if (active) 18 else 13) / zoom
            ring.color = MapArtwork.OUTLINE
            ring.strokeWidth = 5 / zoom
            canvas.drawCircle(point.x, point.y, radius, ring)
            ring.color = if (active) Color.WHITE else JunctionMap.YELLOW
            ring.strokeWidth = 2.5f / zoom
            canvas.drawCircle(point.x, point.y, radius, ring)
        }
    }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        NewLayoutsButton(session, sheets)
        Spacer(Modifier.weight(1f))
        DoneButton(session)
        // The panel shows while a junction is picked. Closing the sheet, by
        // Done, Back or a tap beside it, puts the junction down.
        LaunchedEffect(sheets) {
            snapshotFlow { (tool.panel != null) to sheets.shown }.collect { (open, shown) ->
                if (!open) {
                    if (shown != null && shown === sheet) sheets.close()
                    sheet = null
                } else if (shown == null) {
                    if (sheet != null) {
                        sheet = null
                        tool.deselect()
                    } else {
                        val panel: @Composable () -> Unit = { JunctionPanel(session, tool, sheets) }
                        sheet = panel
                        sheets.show("Junction", tall = true, content = panel)
                    }
                }
            }
        }
    }
}
