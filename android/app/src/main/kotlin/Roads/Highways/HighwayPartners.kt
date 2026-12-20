package com.playroadwright

import android.graphics.Canvas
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.Camera
import com.playroadwright.game.LayoutTool
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Point
import com.playroadwright.game.RampTool
import com.playroadwright.game.RoadArrow
import com.playroadwright.game.RoundaboutSlipsTool
import com.playroadwright.game.Session
import com.playroadwright.game.fingerEnd
import uniffi.roadwright_native.RoadPlan
import uniffi.roadwright_native.StreetPreview

// The ramps, the roundabout slips and the layouts open from the road
// catalogue, the inspector and the junction panel, so none has a button
// on the play bar.
val highways = ToolEntry(
    partner = {
        when (it) {
            is RampTool -> RampPartner(it)
            is RoundaboutSlipsTool -> SlipsPartner(it)
            is LayoutTool -> LayoutPartner(it)
            else -> null
        }
    },
)

// The app's half of the exit and entrance tool. It highlights the kerbs
// a ramp can leave from, with arrows the way traffic runs, then the ramp,
// its speed-change lane and where it meets the highway.
class RampPartner(private val tool: RampTool) : ToolPartner {
    private val painter = HighwayPainter()
    private val width = RampTool.slipRoad?.width ?: 4f
    private var kerbsOf: MapPaths? = null
    private var kerbs = emptyList<Pair<Path, RoadArrow?>>()
    private var preview: StreetPreview? = null
    private var refused = false
    private var ghosts = emptyList<HighwayPainter.Ghost>()
    private var site: Point? = null

    override fun read() {
        val draft = tool.preview
        val problem = tool.problem != null
        if (draft !== preview || problem != refused) ghosts = draft?.let { ghostsOf(it, problem) }.orEmpty()
        preview = draft
        refused = problem
        site = tool.site?.point
    }

    private fun ghostsOf(draft: StreetPreview, refused: Boolean): List<HighwayPainter.Ghost> {
        if (draft.line.size < 4) return emptyList()
        val colour = if (refused) HighwayPainter.RED else HighwayPainter.YELLOW
        val from = if (refused) 0 else draft.fromLevel
        val to = if (refused) 0 else draft.toLevel
        val lanes = draft.slips.map { painter.ghost(it, width, colour, oneWay = false) }
        return lanes + painter.ghost(
            draft.line, width, colour, oneWay = true,
            from = if (draft.flipped) to else from, to = if (draft.flipped) from else to)
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, zoom: Float) {
        if (kerbsOf !== shapes.paths) {
            kerbsOf = shapes.paths
            kerbs = shapes.paths.snapshot.rampKerbs.map {
                val points = it.points.toFloatArray()
                points.path() to RoadArrow.of(points)
            }
        }
        for ((path, arrow) in kerbs) {
            painter.stroke(canvas, path, KERB, 4 / zoom)
            arrow?.let { painter.arrow(canvas, it, zoom) }
        }
        val colour = if (refused) HighwayPainter.RED else HighwayPainter.YELLOW
        val draft = preview
        if (draft != null && ghosts.isNotEmpty()) {
            for (ghost in ghosts) painter.draw(canvas, ghost, colour, zoom)
            val end = draft.fingerEnd
            val to = if (refused) 0 else draft.toLevel
            painter.dot(canvas, end.x.toFloat(), end.y.toFloat(), MapArtwork.deck(to, colour), zoom)
        }
        site?.let { painter.dot(canvas, it.x.toFloat(), it.y.toFloat(), colour, zoom) }
    }

    override fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> {
        val draft = preview ?: return emptyList()
        return (if (draft.paths.isEmpty()) listOf(draft.line) else draft.paths).map { it.onScreen(camera, center) }
    }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        RoadMenuButton(tool.mode.title, session, sheets)
        Spacer(Modifier.weight(1f))
        HighwayBuildButton(tool.canBuild, tool::build)
    }

    private companion object {
        val KERB = paint(0x44dbad)
    }
}

// The app's half of Roundabout slips: the slip lanes a tap would add.
class SlipsPartner(private val tool: RoundaboutSlipsTool) : ToolPartner {
    private val painter = HighwayPainter()
    private var plan: RoadPlan? = null
    private var ghosts = emptyList<HighwayPainter.Ghost>()

    override fun read() {
        val next = tool.plan
        if (next !== plan) {
            val colour = if (next?.allowed == false) HighwayPainter.RED else HighwayPainter.YELLOW
            ghosts = next?.roads.orEmpty().map { painter.ghost(it.line, it.width, colour, it.oneWay) }
        }
        plan = next
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, zoom: Float) {
        val colour = if (plan?.allowed == false) HighwayPainter.RED else HighwayPainter.YELLOW
        for (ghost in ghosts) painter.draw(canvas, ghost, colour, zoom)
    }

    override fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> =
        plan?.roads.orEmpty().map { it.line.onScreen(camera, center) }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        RoadMenuButton("Roundabout slips", session, sheets)
        Spacer(Modifier.weight(1f))
        HighwayBuildButton(tool.canBuild, tool::build)
    }
}

// Build in the bar of a tool that previews first. It fades until there
// is something to build.
@Composable
fun HighwayBuildButton(enabled: Boolean, build: () -> Unit) {
    BasicText(
        "Build",
        Modifier.defaultMinSize(minHeight = 44.dp).background(sun.copy(alpha = if (enabled) 1f else 0.4f), CircleShape)
            .clickable(enabled, role = Role.Button, onClick = build)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        style = heading.copy(fontSize = 14.sp, color = ink.copy(alpha = if (enabled) 1f else 0.5f)))
}
