package com.playroadwright.junctions

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.junctions.PANEL_HEIGHT
import com.playroadwright.game.junctions.approaches
import com.playroadwright.game.junctions.direction
import com.playroadwright.game.junctions.entries
import com.playroadwright.game.junctions.exitOrder
import com.playroadwright.game.junctions.exits
import com.playroadwright.game.junctions.junctionTurn
import com.playroadwright.game.junctions.label
import com.playroadwright.game.junctions.trafficSummary
import com.playroadwright.game.map.Bounds
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.inspection.FORWARD
import com.playroadwright.layouts.JunctionLayouts
import com.playroadwright.progression.ReportButton
import com.playroadwright.progression.reportFootnote
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.HistoryButtons
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.catalogueCard
import com.playroadwright.sun
import com.playroadwright.towns.DialogButton
import com.playroadwright.towns.Title
import com.playroadwright.towns.TownDialog
import uniffi.roadwright_native.JunctionEdit
import uniffi.roadwright_native.JunctionLane
import uniffi.roadwright_native.JunctionView

// The sheet of the picked junction: its plan and the tabs Layouts, Signs,
// Lights and Lanes, Undo and Redo, Reset junction and Done. Every edit
// saves at once. Ported from the iOS JunctionPanel.
@Composable
internal fun JunctionPanel(session: Session, tool: JunctionTool, sheets: Sheets) {
    val junction = tool.panel
    // Undo took the junction away, the tool closed, or something failed.
    val gone = junction == null || session.tool !== tool || session.error != null
    LaunchedEffect(gone) { if (gone) sheets.close() }
    if (junction == null) return
    var tab by rememberSaveable { mutableIntStateOf(if (tool.showsLanes) LANES else SIGNS) }
    var picked by rememberSaveable { mutableLongStateOf(-1) }
    var confirmReset by rememberSaveable { mutableStateOf(false) }
    fun choose(lane: JunctionLane) {
        picked = lane.id.toLong()
        tool.message = null
    }
    val density = LocalDensity.current.density.toDouble()
    // As tall as the iOS panel opens, so the map shows above it.
    Column(
        Modifier.heightIn(max = PANEL_HEIGHT.dp).onGloballyPositioned { coordinates ->
            val box = coordinates.boundsInWindow()
            // The edge of the sheet, with its handle, lies a little higher.
            val sheet = Bounds(
                box.left / density, box.top / density - 11, box.right / density, box.bottom / density)
            if (tool.sheet != sheet) tool.sheet = sheet
        }.padding(start = 16.dp, end = 16.dp, top = 10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Title("Junction", Modifier.weight(1f))
            HistoryButtons(session)
            ReportButton("Done", action = sheets::close)
        }
        JunctionTabs(tab) {
            tab = it
            tool.message = null
        }
        key(tab) {
            Column(
                Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(2.dp)
                    .padding(bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                if (tab == LAYOUTS) {
                    JunctionLayouts(session, junction)
                } else if (tab == LIGHTS) {
                    SignalControls(session, junction, tool)
                } else {
                    Approaches(junction, tool, tab == SIGNS, picked, ::choose) { tab = it }
                }
                BasicText(
                    junction.trafficSummary, Modifier.fillMaxWidth(),
                    style = reportFootnote.copy(textAlign = TextAlign.Center))
                Divider()
                JunctionButton("Reset junction", enabled = !junction.standard) { confirmReset = true }
            }
        }
    }
    if (confirmReset) {
        val dismiss = { confirmReset = false }
        TownDialog(
            "Reset this junction?", dismiss,
            "Restore automatic lanes and remove local lights and signs. Priority roads stay marked.",
        ) {
            DialogButton("Cancel", action = dismiss)
            DialogButton("Reset", destructive = true) {
                dismiss()
                tool.change(JunctionEdit.Reset)
            }
        }
    }
}

private const val SIGNS = 0
private const val LIGHTS = 1
private const val LANES = 2
private const val LAYOUTS = 3

@Composable
private fun JunctionTabs(tab: Int, choose: (Int) -> Unit) {
    Row(
        Modifier.fillMaxWidth().background(ink.copy(alpha = 0.06f), RoundedCornerShape(15.dp)).padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        for ((index, title) in listOf(LAYOUTS to "Layouts", SIGNS to "Signs", LIGHTS to "Lights", LANES to "Lanes")) {
            val selected = index == tab
            Box(
                Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
                    .junctionChoice(selected, RoundedCornerShape(12.dp), Role.Tab, Color.Transparent) { choose(index) },
                contentAlignment = Alignment.Center,
            ) {
                ChoiceText(title, heading)
            }
        }
    }
}

// The Signs and Lanes tabs: the plan, a row of the roads or lanes that
// come in, and what the chosen one can change.
@Composable
private fun Approaches(
    junction: JunctionView,
    tool: JunctionTool,
    signs: Boolean,
    picked: Long,
    choose: (JunctionLane) -> Unit,
    open: (Int) -> Unit,
) {
    val options = if (signs) junction.approaches else junction.entries
    val chosen = options.firstOrNull { it.id.toLong() == picked } ?: options.firstOrNull()
    JunctionState(junction.state, link = signs) { open(LANES) }
    if (chosen == null) {
        BasicText("No traffic enters here.", Modifier.padding(16.dp), style = heading)
        return
    }
    JunctionDiagram(
        junction, chosen, null, signs, Modifier.fillMaxWidth().height(182.dp),
        link = if (signs) null else { exit -> tool.change(JunctionEdit.Link(chosen.id, exit.id)) }, choose = choose)
    BasicText(
        if (signs) "Traffic from the ${chosen.direction.lowercase()}"
        else "Choose a lane by where traffic comes from. Lane 1 is beside the right kerb.",
        Modifier.fillMaxWidth(), style = heading.copy(textAlign = TextAlign.Center))
    JunctionGrid(88.dp, options, spacing = 5.dp) { lane ->
        val selected = lane.id == chosen.id
        Box(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                .junctionChoice(selected, CircleShape, Role.Button) { choose(lane) },
            contentAlignment = Alignment.Center,
        ) {
            ChoiceText(if (signs) lane.direction else lane.label, caption.copy(fontWeight = FontWeight.Bold))
        }
    }
    if (signs) Signs(junction, chosen, tool) { open(LIGHTS) } else Links(junction, chosen, tool)
}

// Whether the player changed the junction, or a turn that the usual rules
// leave out. The words are about lanes, so on Signs they lead there.
@Composable
private fun JunctionState(words: String, link: Boolean, lanes: () -> Unit) {
    if (!link) {
        BasicText(words, Modifier.fillMaxWidth(), style = reportFootnote.copy(textAlign = TextAlign.Center))
        return
    }
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
            .background(ink.copy(alpha = 0.06f), RoundedCornerShape(12.dp))
            .clickable(onClickLabel = "Show the lanes", role = Role.Button, onClick = lanes)
            .padding(horizontal = 12.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicText(words, Modifier.weight(1f), style = reportFootnote)
        GlyphImage(Glyph.FORWARD, size = 16.dp)
    }
}

@Composable
private fun Signs(junction: JunctionView, lane: JunctionLane, tool: JunctionTool, lights: () -> Unit) {
    if (junction.motorway) {
        BasicText("Joining traffic gives way to the motorway.", style = heading)
        return
    }
    if (junction.lit) {
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 64.dp)
                .background(sun.copy(alpha = 0.35f), RoundedCornerShape(14.dp))
                .clickable(role = Role.Button, onClick = lights),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GlyphImage(JunctionGlyphs.OPEN, size = 20.dp)
            BasicText("Turn off lights to edit signs", style = heading)
        }
    } else {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((index, name) in listOf("None", "Yield", "Stop").withIndex()) {
                val kind = index.toUInt()
                Column(
                    Modifier.weight(1f).defaultMinSize(minHeight = 76.dp).catalogueCard(lane.sign == kind)
                        .clickable(role = Role.Button) {
                            if (lane.sign != kind) tool.change(JunctionEdit.Sign(lane.road, kind))
                        },
                    verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    SignIcon(kind, Modifier.size(29.dp))
                    BasicText(name, style = heading)
                }
            }
        }
    }
    JunctionSwitch(
        "Priority road",
        when {
            junction.lit -> "Lights take precedence here."
            lane.sign > 0u -> "This sign overrides priority here."
            else -> "Applies along the whole road."
        },
        lane.priority,
    ) { tool.change(JunctionEdit.Priority(lane.road, it)) }
}

// Where drivers in the chosen lane may go: turns first, U-turns last.
@Composable
private fun Links(junction: JunctionView, lane: JunctionLane, tool: JunctionTool) {
    val exits = junction.exits
    tool.message?.let {
        BasicText(it, Modifier.fillMaxWidth(), style = caption.copy(color = junctionRed, fontWeight = FontWeight.Bold))
    }
    BasicText("Allowed exits from ${lane.label}", Modifier.fillMaxWidth(), style = heading)
    for (i in lane.exitOrder) {
        val exit = exits[i]
        val active = exit.id in lane.exits
        val turn = lane.turns[i]
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 46.dp)
                .background(if (active) sun.copy(alpha = 0.45f) else ink.copy(alpha = 0.06f), RoundedCornerShape(12.dp))
                .clickable(role = Role.Button) { tool.change(JunctionEdit.Link(lane.id, exit.id)) }
                .semantics { stateDescription = if (active) "Allowed" else "Off" }
                .padding(horizontal = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GlyphImage(TURN_GLYPHS[turn.toInt()], Modifier.width(26.dp), size = 20.dp)
            BasicText(junctionTurn(turn), Modifier.weight(1f), style = heading)
            BasicText("To ${exit.label}", style = heading)
            GlyphImage(if (active) JunctionGlyphs.ALLOWED else JunctionGlyphs.OFF, size = 22.dp)
        }
    }
}

private val TURN_GLYPHS = listOf(JunctionGlyphs.U_TURN, JunctionGlyphs.LEFT, Glyph.UP, JunctionGlyphs.RIGHT)

// The words of a choice, on one line. They shrink in a large font, as a
// word broken across two lines is hard to read.
@Composable
internal fun ChoiceText(text: String, style: TextStyle) {
    BasicText(
        text, Modifier.padding(horizontal = 4.dp), style = style, maxLines = 1,
        autoSize = TextAutoSize.StepBased(minFontSize = style.fontSize * 0.5f, maxFontSize = style.fontSize))
}

// A choice among others, such as a tab or a road, in sun while chosen.
internal fun Modifier.junctionChoice(
    selected: Boolean,
    shape: Shape,
    role: Role,
    unselected: Color = ink.copy(alpha = 0.06f),
    choose: () -> Unit,
) = background(if (selected) sun else unselected, shape)
    .clickable(role = role, onClick = choose).semantics { this.selected = selected }

// A switch with its words, and a line under them, as the iOS Toggle.
@Composable
internal fun JunctionSwitch(
    title: String,
    detail: String?,
    on: Boolean,
    enabled: Boolean = true,
    change: (Boolean) -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 46.dp)
            .toggleable(on, enabled, role = Role.Switch, onValueChange = change).alpha(if (enabled) 1f else 0.45f),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f).padding(end = 8.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            BasicText(title, style = heading)
            detail?.let { BasicText(it, style = caption.copy(color = ink.copy(alpha = 0.75f))) }
        }
        Box(
            Modifier.size(51.dp, 31.dp).background(if (on) ink else ink.copy(alpha = 0.16f), CircleShape).padding(2.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(Modifier.offset(x = if (on) 20.dp else 0.dp).size(27.dp).background(Color.White, CircleShape))
        }
    }
}

// Bold words that do something, dimmed while they cannot.
@Composable
internal fun JunctionButton(title: String, enabled: Boolean = true, action: () -> Unit) {
    BasicText(
        title,
        Modifier.defaultMinSize(minHeight = 44.dp).clickable(enabled, role = Role.Button, onClick = action)
            .alpha(if (enabled) 1f else 0.45f).padding(horizontal = 8.dp, vertical = 12.dp),
        style = heading)
}

// Items in as many equal columns of at least `minimum` as fit, as the
// iOS adaptive grid lays them out. It does not scroll by itself.
@Composable
internal fun <T> JunctionGrid(
    minimum: Dp,
    items: List<T>,
    spacing: Dp = 8.dp,
    item: @Composable (T) -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val columns = maxOf(1, ((maxWidth + spacing) / (minimum + spacing)).toInt())
        Column(verticalArrangement = Arrangement.spacedBy(spacing)) {
            for (row in items.chunked(columns)) {
                Row(horizontalArrangement = Arrangement.spacedBy(spacing)) {
                    for (entry in row) Box(Modifier.weight(1f)) { item(entry) }
                    repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}
