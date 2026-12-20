package com.playroadwright

import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.withTranslation
import kotlin.math.log2
import kotlin.math.pow
import kotlin.math.round
import com.playroadwright.game.BuildingTool
import com.playroadwright.game.Camera
import com.playroadwright.game.Point
import com.playroadwright.game.Session
import com.playroadwright.game.sourceLines
import uniffi.roadwright_native.BuildingSite
import uniffi.roadwright_native.BuildingTarget
import uniffi.roadwright_native.Plot

// The app's half of the building tool. It draws in metres: the site under
// the finger with how far the building reaches, the rings of the
// buildings that would spoil it and the selected building. In the tool
// bar it shows the building, which opens the catalogue.
class BuildingPartner(private val tool: BuildingTool, lots: LotArt) : ToolPartner {
    private val art = MapArtwork(lots)
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val lot = RectF()
    private var site: BuildingSite? = null
    private var selection: BuildingTarget? = null
    private var removing = false
    // What of the map the canvas shows, in metres.
    private val clip = Rect()
    // The dashes of a noise ring for the zoom of the map and that of the
    // lens. A zoom picks the nearest quarter octave, so a pinch makes a
    // new one only now and then.
    private val dashSteps = floatArrayOf(Float.NaN, Float.NaN)
    private val dashes = arrayOfNulls<DashPathEffect>(2)
    private var newest = 0

    override fun read() {
        site = tool.site
        selection = tool.selection
        removing = tool.mode == BuildingTool.Mode.Remove
    }

    // An allowed site says more in the line above the bar.
    override val lensRoom: Double get() = if (site?.allowed == true) 134.0 else 110.0

    override fun draw(canvas: Canvas, shapes: MapShapes, zoom: Float) {
        val site = site
        site?.let { influences(canvas, it, zoom) }
        selection?.let { building(canvas, it.plot, zoom, if (removing) RED else YELLOW) }
        val plot = site?.plot ?: return
        val colour = if (site.allowed) GREEN else RED
        if (site.reach > 0) {
            fill.color = paint(colour, 0.12f)
            canvas.drawCircle(plot.x, plot.y, site.reach, fill)
            stroke(canvas, plot.x, plot.y, site.reach, GUIDE, 1.5f / zoom)
        }
        building(canvas, plot, zoom, colour)
    }

    // The buildings whose air or noise would reach the site, as rings in
    // map metres. A ring that does not reach the site is faint.
    private fun influences(canvas: Canvas, site: BuildingSite, zoom: Float) {
        if (site.sources.isEmpty() || !canvas.getClipBounds(clip)) return
        for (source in site.sources) {
            // Skip a ring the canvas does not show.
            val r = source.radius
            if (source.x + r < clip.left || source.x - r > clip.right || source.y + r < clip.top || source.y - r > clip.bottom) {
                continue
            }
            line.pathEffect = if (source.noise) dash(zoom) else null
            val colour = paint(if (source.noise) NOISE else AIR, if (source.active) 0.95f else 0.45f)
            stroke(canvas, source.x, source.y, source.radius, colour, 2 / zoom)
        }
        line.pathEffect = null
    }

    // About 5 points of dash and 6 of gap on screen.
    private fun dash(zoom: Float): DashPathEffect {
        val step = 2f.pow(round(log2(zoom) * 4) / 4)
        for (i in 0..1) if (dashSteps[i] == step) return dashes[i]!!
        newest = 1 - newest
        dashSteps[newest] = step
        return DashPathEffect(floatArrayOf(5 / step, 6 / step), 0f).also { dashes[newest] = it }
    }

    // The same roof as the finished lot, with a coloured edge.
    private fun building(canvas: Canvas, plot: Plot, zoom: Float, colour: Int) {
        art.building(canvas, plot, FULL_ART)
        canvas.withTranslation(plot.x, plot.y) {
            // Catalogue art faces down, while a facing angle of zero points right.
            rotate(Math.toDegrees(plot.facing.toDouble()).toFloat() - 90)
            lot.set(-plot.width / 2, -plot.depth / 2, plot.width / 2, plot.depth / 2)
            fill.color = paint(colour, 0.22f)
            drawRect(lot, fill)
            line.color = MapArtwork.OUTLINE
            line.strokeWidth = 4 / zoom
            drawRect(lot, line)
            line.color = paint(colour)
            line.strokeWidth = 2.5f / zoom
            drawRect(lot, line)
        }
    }

    private fun stroke(canvas: Canvas, x: Float, y: Float, radius: Float, colour: Int, width: Float) {
        line.color = colour
        line.strokeWidth = width
        canvas.drawCircle(x, y, radius, line)
    }

    // The lens keeps a clear view from the finger to each ring that
    // reaches the site.
    override fun lines(camera: Camera, center: Point, finger: Point): List<List<Point>> =
        site?.sourceLines(finger) {
            Point(center.x + (it.x - camera.x) * camera.zoom, center.y + (it.y - camera.y) * camera.zoom)
        }.orEmpty()

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        Row(
            Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) { showBuildings(session, sheets) }
                .padding(horizontal = 8.dp).semantics(mergeDescendants = true) {},
            horizontalArrangement = Arrangement.spacedBy(3.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BasicText(tool.name, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 2)
            GlyphImage(Glyph.MORE, size = 12.dp)
        }
        Spacer(Modifier.weight(1f))
        if (tool.mode == BuildingTool.Mode.Remove && tool.selection != null) {
            BasicText(
                "Remove",
                Modifier.defaultMinSize(minHeight = 44.dp).background(REMOVE, CircleShape)
                    .clickable(role = Role.Button, onClick = tool::removeSelected)
                    .clearAndSetSemantics {
                        contentDescription = "Confirm removal"
                        role = Role.Button
                        onClick { tool.removeSelected(); true }
                    }
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                style = heading.copy(color = Color.White, fontSize = 14.sp))
        } else {
            DoneButton(session)
        }
    }

    // Colours as 0xRRGGBB.
    private companion object {
        const val GREEN = 0x2cc686
        const val RED = 0xf24b44
        const val YELLOW = 0xffda4f
        const val AIR = 0xf2695c
        const val NOISE = 0xa64df0
        val GUIDE = paint(INK, 0.6f)
    }
}
