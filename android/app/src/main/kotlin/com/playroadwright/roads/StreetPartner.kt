package com.playroadwright.roads

import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.playroadwright.BackButton
import com.playroadwright.DoneButton
import com.playroadwright.ToolPartner
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.map.Point
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.fingerEnd
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.INK
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.paint
import com.playroadwright.plans.PlanLayer
import com.playroadwright.shared.LabelledHistoryButtons
import com.playroadwright.shared.Sheets
import uniffi.roadwright_native.StreetPreview
import uniffi.roadwright_native.StreetTarget

// The app's half of the street tool. It draws in metres: the open road
// ends, the aimed start, the pin and the street that would be built. In
// the tool bar it shows the kind of road, which opens the catalogue, and
// the road options.
class StreetPartner(private val tool: StreetTool) : ToolPartner {
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private var start: Point? = null
    private var preview: StreetPreview? = null
    private var target: StreetTarget? = null
    private var corner: Point? = null
    private var startLevel = 0
    private var continuing = false
    private val planned = PlanLayer()
    private val plus = Path()
    private val clip = Rect()
    private val bend = Path()
    // The dashes of the guides and of the bend for the zoom of the map
    // and that of the lens, made again only when a zoom changes.
    private class Dashes(val zoom: Float) {
        val guide = DashPathEffect(floatArrayOf(5 / zoom, 4 / zoom), 0f)
        val bend = DashPathEffect(floatArrayOf(4 / zoom, 4 / zoom), 0f)
    }
    private val dashes = arrayOfNulls<Dashes>(2)
    private var guideDash: DashPathEffect? = null
    private var bendDash: DashPathEffect? = null

    override fun read() {
        val draft = tool.preview
        preview = draft
        target = tool.target
        planned.show(draft?.finished ?: target?.finished)
        corner = tool.corner
        startLevel = tool.options.startLevel
        continuing = tool.options.continuing
        // A direct drag has no lasting pin until release.
        start = tool.start ?: draft?.takeIf { it.line.size >= 4 }?.let {
            val i = if (it.flipped) it.line.size - 2 else 0
            Point(it.line[i].toDouble(), it.line[i + 1].toDouble())
        }
    }

    private fun dashes(zoom: Float) {
        var found = dashes[0]
        if (found?.zoom != zoom) {
            found = dashes[1]
            if (found?.zoom != zoom) found = Dashes(zoom)
            dashes[1] = dashes[0]
            dashes[0] = found
        }
        guideDash = found.guide
        bendDash = found.bend
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        dashes(zoom)
        planned.draw(canvas, shapes, art, zoom)
        targets(canvas, shapes, art, zoom)
        guides(canvas, (target?.guides ?: preview?.guides).orEmpty(), zoom)
        // A plan has marks of its own at the place it would start from.
        target?.takeIf { it.finished == null || !it.allowed }?.let {
            val colour = if (it.allowed) MapArtwork.deck(it.level, YELLOW) else RED
            dot(canvas, it.x, it.y, colour, zoom)
        }
        val start = start ?: return
        val draft = preview
        val colour = if (draft?.allowed == false) RED else YELLOW
        if (draft != null && draft.line.size >= 4) {
            val end = draft.fingerEnd
            corner?.let { bend ->
                line.pathEffect = bendDash
                line.strokeWidth = 1.5f / zoom
                line.color = GUIDE
                this.bend.rewind()
                this.bend.moveTo(start.x.toFloat(), start.y.toFloat())
                this.bend.lineTo(bend.x.toFloat(), bend.y.toFloat())
                this.bend.lineTo(end.x.toFloat(), end.y.toFloat())
                canvas.drawPath(this.bend, line)
                line.pathEffect = null
                dot(canvas, bend.x.toFloat(), bend.y.toFloat(), colour, zoom)
            }
        }
        if (continuing) {
            pin(canvas, start, zoom)
        } else if (draft?.finished == null) {
            dot(canvas, start.x.toFloat(), start.y.toFloat(), MapArtwork.deck(startLevel, colour), zoom)
        }
    }

    // Where the next street goes on from, with a plus. It stays distinct
    // from snap targets and refusals.
    private fun pin(canvas: Canvas, at: Point, zoom: Float) {
        val r = 14 / zoom
        val x = at.x.toFloat()
        val y = at.y.toFloat()
        fill.color = MapArtwork.OUTLINE
        canvas.drawCircle(x, y, r, fill)
        plus.rewind()
        plus.addCircle(x, y, r, Path.Direction.CW)
        plus.moveTo(x - r / 2, y)
        plus.lineTo(x + r / 2, y)
        plus.moveTo(x, y - r / 2)
        plus.lineTo(x, y + r / 2)
        stroke(canvas, plus, YELLOW, 3 / zoom)
    }

    // The street and the pin. The lens keeps away from them.
    override fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> {
        val draft = preview
        val start = start
        if (draft == null) return if (start == null) emptyList() else listOf(listOf(camera.screen(start, center), finger))
        val paths = if (draft.paths.isEmpty()) listOf(draft.line) else draft.paths
        val lines = paths.map { it.onScreen(camera, center) }
        val bend = corner
        if (start == null || bend == null) return lines
        return lines + listOf(listOf(camera.screen(start, center), camera.screen(bend, center), finger))
    }

    // While a street goes on from the end of the last one, Back starts a
    // new street instead, as on iOS.
    @Composable
    override fun RowScope.Navigation(session: Session, sheets: Sheets) {
        val fresh = tool.start != null && tool.options.continuing
        BackButton(session, if (fresh) ({ NewStreet() }) else null)
        LabelledHistoryButtons(session)
    }

    @Composable
    private fun NewStreet() = BasicText(
        "New\nstreet",
        Modifier.clearAndSetSemantics { contentDescription = "Start a new street" },
        style = caption.copy(fontWeight = FontWeight.Bold, textAlign = TextAlign.Center), maxLines = 2)

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        RoadMenuButton(label, session, sheets)
        Spacer(Modifier.weight(1f))
        RoadOptionsButton(session, sheets, tool)
        Spacer(Modifier.width(6.dp))
        DoneButton(session)
    }

    // The name of the road. A divided highway says which way it builds.
    private val label: String
        get() {
            val road = tool.road
            if (!road.divided) return road.name
            val name = road.name.replace("Three-lane ", "").split(" ")
                .joinToString(" ") { word -> word.lowercase().replaceFirstChar { it.uppercase() } }
            return if (tool.paired) "$name ${road.forward}+${road.forward}" else "$name ${road.forward} ↑"
        }

    // Every open road end is a place to start from. Zoomed out, where the
    // map shows no lane markings, the arrows show which way one-way roads
    // run.
    private fun targets(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) {
        if (!canvas.getClipBounds(clip)) return
        val margin = 20 / zoom
        fun shows(x: Float, y: Float) =
            x + margin >= clip.left && x - margin <= clip.right && y + margin >= clip.top && y - margin <= clip.bottom
        if (zoom < MapArtwork.MARKING_ZOOM) {
            for (arrow in shapes.paths.directions) if (shows(arrow.x, arrow.y)) art.direction(canvas, arrow, zoom)
        }
        for (end in shapes.paths.ends) {
            if (!shows(end.x, end.y)) continue
            val colour = MapArtwork.deck(end.level, YELLOW)
            val r = 6 / zoom
            stroke(canvas, end.x, end.y, r, MapArtwork.OUTLINE, 5 / zoom)
            stroke(canvas, end.x, end.y, r, colour, 2.5f / zoom)
        }
    }

    // Lines that show how the street lines up with others nearby.
    private fun guides(canvas: Canvas, lines: List<Float>, zoom: Float) {
        if (lines.isEmpty()) return
        line.pathEffect = guideDash
        line.strokeWidth = 1.5f / zoom
        line.color = GUIDE
        for (i in 0..lines.size - 4 step 4) canvas.drawLine(lines[i], lines[i + 1], lines[i + 2], lines[i + 3], line)
        line.pathEffect = null
    }

    private fun dot(canvas: Canvas, x: Float, y: Float, colour: Int, zoom: Float) {
        val r = 9 / zoom
        fill.color = colour
        canvas.drawCircle(x, y, r, fill)
        stroke(canvas, x, y, r, MapArtwork.OUTLINE, 2 / zoom)
        fill.color = MapArtwork.OUTLINE
        canvas.drawCircle(x, y, r * 0.27f, fill)
    }

    private fun stroke(canvas: Canvas, x: Float, y: Float, radius: Float, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawCircle(x, y, radius, line)
    }

    private fun stroke(canvas: Canvas, path: Path, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawPath(path, line)
    }

    private companion object {
        val YELLOW = paint(0xffd84d)
        val RED = paint(0xde4946)
        val GUIDE = paint(INK, 0.65f)
    }
}

// A point on the map, on the screen in points.
internal fun Camera.screen(at: Point, center: Point) =
    Point(center.x + (at.x - x) * zoom, center.y + (at.y - y) * zoom)

// A line of x and y in metres, on the screen in points.
internal fun List<Float>.onScreen(camera: Camera, center: Point): List<Point> =
    (0 until size - 1 step 2).map { camera.screen(Point(this[it].toDouble(), this[it + 1].toDouble()), center) }
