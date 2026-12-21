package com.playroadwright.layouts

import android.graphics.Canvas
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.core.graphics.withSave
import com.playroadwright.ToolHint
import com.playroadwright.ToolPartner
import com.playroadwright.game.Session
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.interchange
import com.playroadwright.game.map.Point
import com.playroadwright.game.tools.Tool
import com.playroadwright.game.towns.Camera
import com.playroadwright.heading
import com.playroadwright.inspection.card
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.paper
import com.playroadwright.roads.RoadMenuButton
import com.playroadwright.roads.highways.HighwayBuildButton
import com.playroadwright.roads.highways.LAYOUT_ROTATE
import com.playroadwright.roads.onScreen
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import uniffi.roadwright_native.LayoutPreview

// The app's half of the layout tool. It draws the preview over the map.
// An interchange shows no magnifier, since a drag turns it, and a small
// picture of the whole of it beside the hint. In the bar, the name opens
// the catalogue again, then come the rotation menu and Build.
class LayoutPartner(private val tool: LayoutTool) : ToolPartner {
    private val map = LayoutMap()
    private var preview: LayoutPreview? = null
    private var shapes: LayoutMap.Shapes? = null

    override fun read() {
        val draft = tool.preview
        if (draft !== preview) shapes = draft?.let(LayoutMap::Shapes)
        preview = draft
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        val draft = preview ?: return
        map.draw(canvas, art, draft, this.shapes ?: return, zoom)
    }

    override val lensRoom: Double? get() = if (tool.choice.interchange) null else 110.0

    override fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> =
        preview?.roads.orEmpty().map { it.points.onScreen(camera, center) }

    @Composable
    override fun Feedback(tool: Tool) {
        val draft = this.tool.preview
        if (draft == null || !this.tool.choice.interchange) return ToolHint(tool)
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            InterchangeOverview(draft)
            ToolHint(tool)
        }
    }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        RoadMenuButton(tool.choice.name, session, sheets)
        Spacer(Modifier.weight(1f))
        if (tool.choice.interchange) InterchangeRotation(tool)
        Spacer(Modifier.width(6.dp))
        HighwayBuildButton(tool.canBuild, tool::build)
    }
}

// The angles the rotation menu turns a placed interchange by.
private val turns = listOf(1, 5, 15, 90)

// Turn a placed interchange that does not sit on a highway. Ported from
// the iOS InterchangeRotation menu.
@Composable
private fun InterchangeRotation(tool: LayoutTool) {
    if (!tool.released || tool.preview?.aligned != false) return
    var open by rememberSaveable { mutableStateOf(false) }
    Box {
        Box(
            Modifier.size(44.dp).clickable(role = Role.Button) { open = true }.semantics {
                contentDescription = "Rotate interchange"
                stateDescription = "${tool.site?.degrees ?: 0}°"
            },
            contentAlignment = Alignment.Center,
        ) { GlyphImage(Glyph.LAYOUT_ROTATE) }
        if (open) {
            Popup(
                alignment = Alignment.BottomCenter, offset = IntOffset(0, -150),
                onDismissRequest = { open = false },
            ) {
                Column(Modifier.card().padding(4.dp)) {
                    for (step in turns) {
                        Row {
                            for (degrees in listOf(-step, step)) {
                                BasicText(
                                    "${if (degrees > 0) "+" else ""}$degrees°",
                                    Modifier.defaultMinSize(minWidth = 72.dp, minHeight = 44.dp)
                                        .clickable(role = Role.Button) {
                                            open = false
                                            tool.rotate(degrees)
                                        }.padding(horizontal = 16.dp, vertical = 12.dp),
                                    style = heading)
                            }
                        }
                    }
                }
            }
        }
    }
}

// A small picture of the whole interchange beside the hint, conflicts
// in red. Ported from the iOS InterchangeOverview.
@Composable
private fun InterchangeOverview(draft: LayoutPreview) {
    val map = remember { LayoutMap() }
    val roads = remember(draft) { LayoutMap.Roads(draft.roads) }
    val bounds = roads.bounds
    Canvas(Modifier.size(56.dp).background(paper, CircleShape).clearAndSetSemantics {}) {
        if (bounds.left > bounds.right) return@Canvas
        val scale = (size.minDimension - 10.dp.toPx()) / maxOf(bounds.width(), bounds.height(), 1f)
        drawIntoCanvas {
            it.nativeCanvas.withSave {
                translate(size.width / 2, size.height / 2)
                scale(scale, scale)
                translate(-bounds.centerX(), -bounds.centerY())
                map.ramps(this, roads, scale / density, LayoutMap.OVERVIEW, draft.conflicts)
            }
        }
    }
}
