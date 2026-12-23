package com.playroadwright.transit

import android.graphics.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.ToolButton
import com.playroadwright.ToolEntry
import com.playroadwright.ToolPartner
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.buses
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.junctions.JunctionGlyphs
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.HistoryButtons
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.ToolLabel
import com.playroadwright.sun
import com.playroadwright.towns.DialogButton
import com.playroadwright.towns.TownDialog

// The Transport button of the play bar opens the bus tool on its manager.
val transport = ToolEntry(
    partner = { (it as? BusTool)?.let(::BusPartner) },
    button = ToolButton("Transport", Glyph.TRANSIT_BUS) { session, _ -> session.buses() },
)

// The app's half of the bus tool: the lines and stops over the map, the
// bar, and the manager in a sheet whenever the tool has a page open.
// Ported from the iOS BusBack, BusControls and BusMap.
class BusPartner(private val tool: BusTool) : ToolPartner {
    private val map = BusMap()
    // The manager as the sheet host shows it. The model keeps this
    // partner, so a turn of the phone still knows the sheet as its own.
    private var sheet: (@Composable () -> Unit)? = null
    // The page went first, so the sheet that goes with it must not close a
    // page that opened since.
    private var leaving = false

    override fun read() = map.read(tool.transit)

    override fun draw(canvas: Canvas, shapes: MapShapes, art: MapArtwork, zoom: Float) = map.draw(canvas, zoom)

    // While a line is drawn: Cancel, and Undo and Redo of one stop edit.
    // Otherwise Close, unless a stop is being placed, and the town's Undo
    // and Redo.
    @Composable
    override fun RowScope.Navigation(session: Session, sheets: Sheets) {
        Manager(session, sheets)
        val transit = tool.transit
        val enabled = !tool.busy
        val draft = transit.draft
        if (draft != null) {
            BarButton("Cancel", Glyph.CLOSE, 56, enabled) { tool.discarding = true }
            StopEdit(Glyph.UNDO, "Undo stop edit", enabled && draft.canUndo, tool::undoStop)
            StopEdit(Glyph.REDO, "Redo stop edit", enabled && draft.canRedo, tool::redoStop)
            if (tool.discarding) {
                TownDialog("Discard route changes?", { tool.discarding = false }) {
                    DialogButton("Keep editing") { tool.discarding = false }
                    DialogButton("Discard changes", destructive = true) { tool.discard() }
                }
            }
        } else {
            if (!transit.placing) {
                BarButton("Close", Glyph.CLOSE, 52, enabled, "Close transport") {
                    session.cue(Cue.CLOSE)
                    session.stopDrawing()
                }
            }
            HistoryButtons(session)
        }
    }

    // The number of stops and Review, Done while placing a stop, or the
    // manager and a new line.
    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {
        val transit = tool.transit
        val enabled = !tool.busy
        val bold = heading.copy(fontSize = 14.sp)
        val draft = transit.draft
        when {
            draft != null -> {
                BasicText(
                    if (draft.stops.size == 1) "1 stop" else "${draft.stops.size} stops",
                    style = caption.copy(fontWeight = FontWeight.Bold))
                Spacer(Modifier.weight(1f))
                LocalMapLayers.current?.let { DemandSwitch(it) }
                Spacer(Modifier.width(6.dp))
                Capsule("Review", enabled, padding = 8, action = tool::review)
            }
            transit.placing -> {
                BasicText("Place stop", style = bold)
                Spacer(Modifier.weight(1f))
                Capsule("Done", enabled, padding = 12) { session.buses() }
            }
            else -> {
                Box(
                    Modifier.defaultMinSize(48.dp, 44.dp).clickable(enabled, role = Role.Button) { session.buses() },
                    contentAlignment = Alignment.Center,
                ) {
                    BasicText("Lines", style = bold)
                }
                Spacer(Modifier.weight(1f))
                Capsule("New", enabled, padding = 10, glyph = Glyph.TRANSIT_PLUS, label = "New line") { tool.startLine() }
            }
        }
    }

    // Closing the sheet closes the page, unless it only left the screen
    // with a turn of the phone.
    private fun managerSheet(session: Session, sheets: Sheets): @Composable () -> Unit = {
        BusManager(tool, session)
        DisposableEffect(Unit) {
            onDispose { if (sheets.shown !== sheet && !leaving) tool.closePage() }
        }
    }

    // The manager shows in the shared sheet while the tool has a page.
    // Closing the sheet, by Back or a tap beside it, closes the page.
    @Composable
    private fun Manager(session: Session, sheets: Sheets) {
        val content = sheet ?: managerSheet(session, sheets).also { sheet = it }
        val open = tool.transit.page != null
        LaunchedEffect(open) {
            leaving = !open
            if (open && sheets.shown !== content) sheets.show(content = content)
            if (!open && sheets.shown === content) sheets.close()
        }
        // A tool that closes, such as for another town, takes its sheet.
        DisposableEffect(Unit) {
            onDispose { if (session.tool !== tool && sheets.shown === content) sheets.close() }
        }
    }
}

// A glyph over a short name, at the start of the bar.
@Composable
private fun BarButton(title: String, glyph: Glyph, width: Int, enabled: Boolean, label: String = title, action: () -> Unit) {
    Box(
        Modifier.size(width.dp, 48.dp).clickable(enabled, role = Role.Button, onClick = action)
            .alpha(if (enabled) 1f else 0.45f),
        contentAlignment = Alignment.Center,
    ) {
        ToolLabel(title, glyph, if (label == title) Modifier else Modifier.clearAndSetSemantics { contentDescription = label })
    }
}

@Composable
private fun StopEdit(glyph: Glyph, label: String, enabled: Boolean, action: () -> Unit) {
    Box(
        Modifier.size(44.dp).clickable(enabled, role = Role.Button, onClick = action)
            .semantics { contentDescription = label }.alpha(if (enabled) 1f else 0.32f),
        contentAlignment = Alignment.Center,
    ) {
        GlyphImage(glyph, size = 18.dp)
    }
}

// Where people want to go, under the route while it takes shape. It is the
// demand layer of the map, so the switch follows the layer.
@Composable
private fun DemandSwitch(layers: MapLayers) {
    val on = layers.shownLayer == MapLayer.DEMAND
    Row(
        Modifier.defaultMinSize(minHeight = 48.dp)
            .toggleable(on, role = Role.Switch) { layers.showLayer(if (on) null else MapLayer.DEMAND) }
            .padding(vertical = 4.dp)
            .border(if (on) 2.dp else 1.dp, ink.copy(alpha = if (on) 0.9f else 0.3f), CircleShape)
            .padding(horizontal = 9.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(if (on) JunctionGlyphs.ALLOWED else JunctionGlyphs.OFF, size = 16.dp)
        BasicText("Bus demand", style = heading.copy(fontSize = 14.sp))
    }
}

// The map layers, for a tool that shows one while it draws.
val LocalMapLayers = staticCompositionLocalOf<MapLayers?> { null }

// A yellow capsule in the bar.
@Composable
private fun Capsule(
    title: String,
    enabled: Boolean,
    padding: Int,
    glyph: Glyph? = null,
    label: String = title,
    action: () -> Unit,
) {
    Row(
        Modifier.defaultMinSize(minHeight = 44.dp).background(sun, CircleShape)
            .clickable(enabled, role = Role.Button, onClick = action)
            .then(if (label == title) Modifier else Modifier.clearAndSetSemantics { contentDescription = label })
            .alpha(if (enabled) 1f else 0.45f).padding(horizontal = padding.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        glyph?.let {
            GlyphImage(it, size = 16.dp)
            Spacer(Modifier.width(4.dp))
        }
        BasicText(title, style = heading.copy(fontSize = 14.sp))
    }
}
