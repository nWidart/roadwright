package com.playroadwright

import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Shader
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.graphics.withTranslation
import com.playroadwright.game.Camera
import com.playroadwright.game.Point
import com.playroadwright.game.Session
import com.playroadwright.game.StreetTool
import com.playroadwright.game.fingerEnd
import uniffi.roadwright_native.StreetPreview
import uniffi.roadwright_native.StreetTarget

// The app's half of the street tool. It draws in metres: the open road
// ends, the aimed start, the pin and the street that would be built. In
// the tool bar it shows the kind of road, which opens the catalogue.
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
    private var roadWidth = 8f
    private var startLevel = 0
    // The lines of the preview and their paths, made once for each preview.
    private var ghosts = emptyList<Pair<List<Float>, Path>>()

    override fun read() {
        val draft = tool.preview
        if (draft !== preview) {
            ghosts = draft?.let { if (it.paths.isEmpty()) listOf(it.line) else it.paths }.orEmpty()
                .map { it to it.toFloatArray().path() }
        }
        preview = draft
        target = tool.target
        corner = tool.corner
        roadWidth = tool.road.width
        startLevel = tool.options.startLevel
        // A direct drag has no lasting pin until release.
        start = tool.start ?: draft?.takeIf { it.line.size >= 4 }?.let {
            val i = if (it.flipped) it.line.size - 2 else 0
            Point(it.line[i].toDouble(), it.line[i + 1].toDouble())
        }
    }

    override fun draw(canvas: Canvas, shapes: MapShapes, zoom: Float) {
        targets(canvas, shapes, zoom)
        guides(canvas, (target?.guides ?: preview?.guides).orEmpty(), zoom)
        target?.let {
            val colour = if (it.allowed) MapArtwork.deck(it.level, YELLOW) else RED
            dot(canvas, it.x, it.y, colour, zoom)
        }
        val start = start ?: return
        val draft = preview
        val colour = if (draft?.allowed == false) RED else YELLOW
        if (draft != null && draft.line.size >= 4) {
            val end = draft.fingerEnd
            corner?.let { bend ->
                line.pathEffect = DashPathEffect(floatArrayOf(4 / zoom, 4 / zoom), 0f)
                line.strokeWidth = 1.5f / zoom
                line.color = paint(INK, 0.65f)
                canvas.drawPath(
                    Path().apply {
                        moveTo(start.x.toFloat(), start.y.toFloat())
                        lineTo(bend.x.toFloat(), bend.y.toFloat())
                        lineTo(end.x.toFloat(), end.y.toFloat())
                    },
                    line)
                line.pathEffect = null
                dot(canvas, bend.x.toFloat(), bend.y.toFloat(), colour, zoom)
            }
            val from = if (draft.allowed) draft.fromLevel else 0
            val to = if (draft.allowed) draft.toLevel else 0
            for ((points, path) in ghosts) {
                if (draft.flipped) ghost(canvas, path, points, colour, to, from) else ghost(canvas, path, points, colour, from, to)
            }
            crossings(canvas, draft.marks, zoom)
            dot(canvas, end.x.toFloat(), end.y.toFloat(), MapArtwork.deck(to, colour), zoom)
        }
        dot(canvas, start.x.toFloat(), start.y.toFloat(), MapArtwork.deck(draft?.fromLevel ?: startLevel, colour), zoom)
    }

    // The street and the pin. The lens keeps away from them.
    override fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> {
        fun screen(x: Double, y: Double) =
            Point(center.x + (x - camera.x) * camera.zoom, center.y + (y - camera.y) * camera.zoom)
        val draft = preview
        val start = start
        if (draft == null) return if (start == null) emptyList() else listOf(listOf(screen(start.x, start.y), finger))
        val paths = if (draft.paths.isEmpty()) listOf(draft.line) else draft.paths
        val lines = paths.map { path ->
            (0 until path.size - 1 step 2).map { screen(path[it].toDouble(), path[it + 1].toDouble()) }
        }
        val bend = corner
        if (start == null || bend == null) return lines
        return lines + listOf(listOf(screen(start.x, start.y), screen(bend.x, bend.y), finger))
    }

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        Row(
            Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) { showRoads(session, sheets) }
                .padding(horizontal = 8.dp).semantics(mergeDescendants = true) {},
            horizontalArrangement = Arrangement.spacedBy(3.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BasicText(tool.road.name, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 2)
            GlyphImage(Glyph.MORE, size = 12.dp)
        }
        Spacer(Modifier.weight(1f))
        DoneButton(session)
    }

    // Every open road end is a place to start from.
    private fun targets(canvas: Canvas, shapes: MapShapes, zoom: Float) {
        for (end in shapes.paths.ends) {
            val colour = MapArtwork.deck(end.level, YELLOW)
            val r = 6 / zoom
            stroke(canvas, end.x, end.y, r, MapArtwork.OUTLINE, 5 / zoom)
            stroke(canvas, end.x, end.y, r, colour, 2.5f / zoom)
        }
    }

    // Lines that show how the street lines up with others nearby.
    private fun guides(canvas: Canvas, lines: List<Float>, zoom: Float) {
        if (lines.isEmpty()) return
        line.pathEffect = DashPathEffect(floatArrayOf(5 / zoom, 4 / zoom), 0f)
        line.strokeWidth = 1.5f / zoom
        line.color = paint(INK, 0.65f)
        for (i in 0..lines.size - 4 step 4) canvas.drawLine(lines[i], lines[i + 1], lines[i + 2], lines[i + 3], line)
        line.pathEffect = null
    }

    private fun ghost(canvas: Canvas, path: Path, points: List<Float>, colour: Int, from: Int, to: Int) {
        val level = maxOf(from, to)
        if (level > 0) {
            val offset = level * 2.5f
            canvas.withTranslation(offset, offset) { stroke(this, path, SHADOW, roadWidth + 4) }
        }
        stroke(canvas, path, MapArtwork.OUTLINE, roadWidth + 4)
        if (from == to || points.size < 4) {
            stroke(canvas, path, MapArtwork.deck(to, colour), roadWidth)
            return
        }
        // Only ramps need a gradient, from the first point to the last.
        line.shader = LinearGradient(
            points[0], points[1], points[points.size - 2], points[points.size - 1],
            MapArtwork.deck(from, colour), MapArtwork.deck(to, colour), Shader.TileMode.CLAMP)
        stroke(canvas, path, colour, roadWidth)
        line.shader = null
    }

    // Marks where the street meets a road or passes over one.
    private fun crossings(canvas: Canvas, marks: List<Float>, zoom: Float) {
        for (i in 0..marks.size - 3 step 3) {
            val kind = marks[i + 2]
            if (kind < 3) continue
            canvas.withTranslation(marks[i], marks[i + 1]) {
                scale(1 / zoom, 1 / zoom)
                line.strokeWidth = 2f
                line.color = MapArtwork.OUTLINE
                if (kind == 5f) {
                    // A bridge symbol, distinct from a connected junction.
                    fill.color = paint(0x85d7ff)
                    drawRoundRect(-8f, -7f, 8f, 7f, 3f, 3f, fill)
                    drawRoundRect(-8f, -7f, 8f, 7f, 3f, 3f, line)
                    drawLines(floatArrayOf(-5f, -2f, 5f, -2f, -3f, -2f, -3f, 3f, 3f, -2f, 3f, 3f), line)
                } else {
                    fill.color = paint(if (kind == 4f) 0xde4946 else 0xffffff)
                    drawCircle(0f, 0f, 5f, fill)
                    drawCircle(0f, 0f, 5f, line)
                }
            }
        }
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
        val SHADOW = paint(0x242441, 0.3f)
    }
}
