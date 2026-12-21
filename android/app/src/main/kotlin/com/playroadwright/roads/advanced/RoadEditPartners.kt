package com.playroadwright.roads.advanced

import android.graphics.Canvas
import android.graphics.Path
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.DoneButton
import com.playroadwright.ToolEntry
import com.playroadwright.ToolPartner
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.map.Point
import com.playroadwright.game.roads.advanced.ParallelTool
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.game.roads.advanced.RoadEditTool
import com.playroadwright.game.roads.advanced.RoadGrid
import com.playroadwright.game.roads.advanced.RoadModeTool
import com.playroadwright.game.roads.advanced.TrafficBrush
import com.playroadwright.game.roads.advanced.TrafficTool
import com.playroadwright.game.towns.Camera
import com.playroadwright.heading
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.paint
import com.playroadwright.map.path
import com.playroadwright.roads.onScreen
import com.playroadwright.roads.showRoads
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.sun
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.sin
import uniffi.roadwright_native.LayoutPreview
import uniffi.roadwright_native.RoadPin as RoadAnchor
import uniffi.roadwright_native.RoadPlan

// The road edit tools. They open from the road catalogue and from the
// road card of the inspector, not from the play bar.
val roadEdits = ToolEntry(
    partner = {
        when (it) {
            is RoadEditTool -> RoadEditPartner(it)
            is ParallelTool -> ParallelPartner(it)
            is TrafficTool -> TrafficPartner(it)
            else -> null
        }
    },
)

// The app's half of the road edit tool. It marks the roads the mode
// works on, and draws the edit under the finger in yellow, or in red for a
// refusal, a cut or a lane that goes. A grid shows its first side and
// cross streets until the far edge is chosen.
class RoadEditPartner(private val tool: RoadEditTool) : ToolPartner {
    private val drawing = RoadEditDrawing()
    private var plan: RoadPlan? = null
    private var ghosts = emptyList<Pair<Path, FloatArray>>()
    private var pin: RoadAnchor? = null
    private var grid = RoadGrid()
    private var stops = emptyList<Point>()
    private var colour = RoadEditDrawing.YELLOW
    private val guide = Path()

    override fun read() {
        val next = tool.plan
        if (next !== plan) ghosts = next?.roads.orEmpty().map { it.line.toFloatArray().let { line -> line.path() to line } }
        plan = next
        pin = next?.anchor ?: tool.pin
        if (tool.grid != grid) stops = tool.grid.guide(tool.block)
        grid = tool.grid
        val red = tool.refused || tool.mode.cutting || tool.mode == RoadEditMode.REMOVE_LANE
        colour = if (red) RoadEditDrawing.RED else RoadEditDrawing.YELLOW
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        drawing.targets(canvas, shapes, art, tool.mode, zoom)
        val plan = plan
        if (tool.mode == RoadEditMode.GRID && plan == null) {
            grid(canvas, zoom)
            return
        }
        plan?.roads?.forEachIndexed { i, road ->
            val (path, line) = ghosts[i]
            drawing.ghost(canvas, art, path, line, road.width, road.oneWay, colour, zoom)
        }
        plan?.let { drawing.buildingEffects(canvas, it.buildings, zoom) }
        pin?.let {
            drawing.kerb(canvas, it.x, it.y, it.outward, zoom)
            drawing.dot(canvas, it.x, it.y, colour, zoom)
        }
    }

    // The first side of the grid with a tick at each cross street.
    private fun grid(canvas: Canvas, zoom: Float) {
        val stops = stops
        val first = stops.firstOrNull() ?: return
        val last = stops.last()
        if (stops.size > 1) {
            guide.rewind()
            guide.moveTo(first.x.toFloat(), first.y.toFloat())
            guide.lineTo(last.x.toFloat(), last.y.toFloat())
            val angle = atan2(last.y - first.y, last.x - first.x)
            val dx = (sin(angle) * 12 / zoom).toFloat()
            val dy = (cos(angle) * 12 / zoom).toFloat()
            for (stop in stops) {
                guide.moveTo(stop.x.toFloat() - dx, stop.y.toFloat() + dy)
                guide.lineTo(stop.x.toFloat() + dx, stop.y.toFloat() - dy)
            }
            drawing.stroke(canvas, guide, MapArtwork.OUTLINE, 5 / zoom)
            drawing.stroke(canvas, guide, colour, 2.5f / zoom)
            drawing.dot(canvas, last.x.toFloat(), last.y.toFloat(), colour, zoom)
        }
        drawing.dot(canvas, first.x.toFloat(), first.y.toFloat(), colour, zoom)
    }

    // The magnifier keeps clear of the edit.
    override fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> =
        plan?.roads.orEmpty().map { it.line.onScreen(camera, center) }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        RoadModeButton(tool, session, sheets)
        Spacer(Modifier.weight(1f))
        if (tool.mode.confirms || tool.pending != null) {
            RoadEditButton(tool.mode.confirmation, tool.pending != null, onClick = tool::confirm)
        } else {
            DoneButton(session)
        }
    }
}

// The app's half of the parallel road tool: the road it would build and
// where it meets others, then Build.
class ParallelPartner(private val tool: ParallelTool) : ToolPartner {
    private val drawing = RoadEditDrawing()
    private var preview: LayoutPreview? = null
    private var roads = emptyList<Pair<Path, FloatArray>>()
    private var lanes = emptyList<Pair<Path, FloatArray>>()
    // Which roads cross another, by index.
    private var blocked = BooleanArray(0)

    override fun read() {
        val next = tool.preview
        if (next !== preview) {
            roads = next?.roads.orEmpty().map { it.points.toFloatArray().let { line -> line.path() to line } }
            lanes = next?.lanes.orEmpty().map { it.toFloatArray().let { line -> line.path() to line } }
            blocked = BooleanArray(roads.size)
            val conflicts = next?.conflicts.orEmpty()
            for (i in 2 until conflicts.size step 3) {
                val road = conflicts[i].toInt()
                if (road in blocked.indices) blocked[road] = true
            }
        }
        preview = next
    }

    // Ported from the iOS `LayoutMap`, for a layout with no ring.
    override fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        drawing.targets(canvas, shapes, art, tool.mode, zoom)
        val draft = preview ?: return
        val colour = if (draft.allowed) RoadEditDrawing.GREEN else RED
        val surface = if (draft.conflicts.isEmpty()) colour else BLUE
        // Ground roads first, each layer outlined before it is filled.
        for (raised in BOTH) {
            for (filled in BOTH) {
                for (i in draft.roads.indices) {
                    val road = draft.roads[i]
                    if (road.raised != raised) continue
                    val width = maxOf(road.width, 1.6f / zoom)
                    val fill = if (blocked[i]) RED else surface
                    drawing.stroke(
                        canvas, roads[i].first, if (filled) fill else MapArtwork.OUTLINE,
                        width + if (filled) 0f else 2 / zoom)
                }
            }
            for (i in draft.roads.indices) {
                val road = draft.roads[i]
                if (road.raised == raised && road.oneWay) drawing.arrow(canvas, art, roads[i].second, zoom)
            }
        }
        for (i in 0..draft.conflicts.size - 3 step 3) {
            val x = draft.conflicts[i]
            val y = draft.conflicts[i + 1]
            val r = 7 / zoom
            drawing.fill.color = RED
            canvas.drawCircle(x, y, r, drawing.fill)
            drawing.line.color = MapArtwork.OUTLINE
            drawing.line.strokeWidth = 1.5f / zoom
            canvas.drawCircle(x, y, r, drawing.line)
            val cross = 3 / zoom
            drawing.line.color = android.graphics.Color.WHITE
            drawing.line.strokeWidth = 2 / zoom
            canvas.drawLine(x - cross, y - cross, x + cross, y + cross, drawing.line)
            canvas.drawLine(x - cross, y + cross, x + cross, y - cross, drawing.line)
        }
        for ((path, line) in lanes) {
            drawing.stroke(canvas, path, MapArtwork.OUTLINE, maxOf(2f, 2 / zoom) + 1.5f / zoom)
            drawing.stroke(canvas, path, RoadEditDrawing.YELLOW, maxOf(2f, 2 / zoom))
            drawing.arrow(canvas, art, line, zoom)
        }
        val meets = draft.meets
        for (i in 0..meets.size - 2 step 2) {
            val r = 5 / zoom
            drawing.fill.color = if (draft.allowed) RoadEditDrawing.YELLOW else android.graphics.Color.WHITE
            canvas.drawCircle(meets[i], meets[i + 1], r, drawing.fill)
            drawing.line.color = MapArtwork.OUTLINE
            drawing.line.strokeWidth = 2 / zoom
            canvas.drawCircle(meets[i], meets[i + 1], r, drawing.line)
        }
    }

    override fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> =
        preview?.roads.orEmpty().map { it.points.onScreen(camera, center) }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        RoadModeButton(tool, session, sheets)
        Spacer(Modifier.weight(1f))
        RoadEditButton("Build", tool.canBuild, onClick = tool::build)
    }

    private companion object {
        val RED = paint(0xf24b44)
        // False, then true, with no list made on each frame.
        val BOTH = booleanArrayOf(false, true)
        val BLUE = paint(0x9fc8df)
    }
}

// The app's half of the traffic brush: the one-way arrows when zoomed
// out, the swept strip, the rings of the vehicles it picked, then Clear.
class TrafficPartner(private val tool: TrafficTool) : ToolPartner {
    private val drawing = RoadEditDrawing()
    private var brush = TrafficBrush()
    private var path: Path? = null

    override fun read() {
        val next = tool.brush
        if (next.path !== brush.path) path = next.path.takeIf { it.size > 2 }?.toFloatArray()?.path()
        brush = next
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        drawing.targets(canvas, shapes, art, tool.mode, zoom)
        val brush = brush
        if (brush.path.isEmpty()) return
        val tipX = brush.path[brush.path.size - 2]
        val tipY = brush.path[brush.path.size - 1]
        val strip = path
        if (strip == null) {
            drawing.fill.color = SHADE
            canvas.drawCircle(tipX, tipY, 18f, drawing.fill)
        } else {
            drawing.stroke(canvas, strip, SHADE, 36f)
        }
        drawing.line.color = RoadEditDrawing.RED
        drawing.line.strokeWidth = 1.5f / zoom
        canvas.drawCircle(tipX, tipY, 18f, drawing.line)
        val radius = maxOf(3f, 5 / zoom)
        val vehicles = brush.vehicles
        for (i in 0..vehicles.size - 2 step 2) {
            drawing.line.color = android.graphics.Color.WHITE
            drawing.line.strokeWidth = 4 / zoom
            canvas.drawCircle(vehicles[i], vehicles[i + 1], radius, drawing.line)
            drawing.line.color = RoadEditDrawing.RED
            drawing.line.strokeWidth = 2 / zoom
            canvas.drawCircle(vehicles[i], vehicles[i + 1], radius, drawing.line)
        }
    }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        RoadModeButton(tool, session, sheets)
        Spacer(Modifier.weight(1f))
        RoadEditButton("Clear", tool.brush.canClear, "Clear selected vehicles", tool::clear)
    }

    private companion object {
        val SHADE = paint(0xde4946, 0.18f)
    }
}

// The name of the open road tool in its bar, which opens the road
// catalogue. An upgrade also says so under the road's name.
@Composable
private fun RoadModeButton(tool: RoadModeTool, session: Session, sheets: Sheets) {
    val title = roadModeLabel(tool)
    val upgrade = tool.mode == RoadEditMode.UPGRADE
    Row(
        Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) { showRoads(session, sheets) }
            .padding(horizontal = 8.dp)
            .clearAndSetSemantics {
                contentDescription = title
                if (upgrade) stateDescription = "Upgrade"
            },
        horizontalArrangement = Arrangement.spacedBy(3.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            BasicText(title, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 2)
            if (upgrade) BasicText("Upgrade", style = caption.copy(fontSize = 11.sp))
        }
        GlyphImage(Glyph.MORE, size = 12.dp)
    }
}

// What the bar calls the open tool, as on iOS.
private fun roadModeLabel(tool: RoadModeTool): String {
    val mode = tool.mode
    if (mode == RoadEditMode.RESHAPE || mode.standalone) return mode.title
    if (tool is ParallelTool) return "Parallel · ${tool.spacing} m"
    if (tool is RoadEditTool && mode == RoadEditMode.GRID) return "Grid · ${tool.block} m"
    val road = tool.road
    if (!road.divided) return road.name
    val name = road.name.replace("Three-lane ", "").split(" ")
        .joinToString(" ") { word -> word.lowercase().replaceFirstChar { it.uppercase() } }
    return "$name ${road.forward} ↑"
}

// The button that confirms a previewed edit: yellow when there is one to
// confirm, dimmed until then.
@Composable
private fun RoadEditButton(title: String, enabled: Boolean, description: String? = null, onClick: () -> Unit) {
    BasicText(
        title,
        Modifier.defaultMinSize(minWidth = 44.dp, minHeight = 44.dp)
            .background(if (enabled) sun else Color.Transparent, CircleShape)
            .clickable(enabled, role = Role.Button, onClick = onClick)
            .then(if (description == null) Modifier else Modifier.semantics { contentDescription = description })
            .alpha(if (enabled) 1f else 0.4f)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        style = heading.copy(fontSize = 14.sp))
}
