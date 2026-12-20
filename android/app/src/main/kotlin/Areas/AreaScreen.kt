package com.playroadwright

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import com.playroadwright.game.AreaDraft
import com.playroadwright.game.AreaPlanner
import com.playroadwright.game.AreaReport
import com.playroadwright.game.Cue
import com.playroadwright.game.Session
import com.playroadwright.game.landSummary
import com.playroadwright.game.planAreas

// Open Towns & districts from the menu.
fun openAreas(model: PlayModel) {
    model.session.planAreas()
}

// The play screen under the planner, which a screen reader skips while
// the planner covers it, as on iOS.
fun Modifier.underAreaPlanner(session: Session): Modifier =
    if (session.tool is AreaPlanner) clearAndSetSemantics {} else this

// Towns & districts as a full screen over the map, while the planner is
// open. Ported from the iOS AreaScreen.
@Composable
fun AreaCover(model: PlayModel) {
    val planner = model.session.tool as? AreaPlanner ?: return
    Box(
        Modifier.fillMaxSize().background(paper)
            // Touches stay on the planner.
            .pointerInput(Unit) { detectTapGestures { } }
            .safeDrawingPadding(),
        contentAlignment = Alignment.Center,
    ) {
        val report = planner.report
        val failure = planner.failure
        when {
            report != null -> AreaEditor(model, planner, report)
            failure != null -> Column(horizontalAlignment = Alignment.CenterHorizontally) {
                BasicText(failure, Modifier.padding(16.dp), style = heading)
                AreaButton("Close") { model.session.stopDrawing() }
            }
            else -> BasicText("Opening towns & districts…", style = heading)
        }
    }
}

@Composable
private fun AreaEditor(model: PlayModel, planner: AreaPlanner, report: AreaReport) {
    val session = model.session
    val draft = planner.draft
    // A stroke in progress holds the bars, as on iOS.
    val stroking = draft?.cursor != null
    val density = LocalDensity.current
    var fitted by rememberSaveable { mutableStateOf(false) }
    val details = { showAreaDetails(model, planner) }
    // The bars and the map's buttons stop growing where the play bars do.
    BarText { Box {
        Column(
            Modifier.fillMaxSize().alpha(if (planner.applying) 0.6f else 1f),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            AreaHeader(model, planner, report, enabled = !stroking && !planner.applying, details)
            Box(
                Modifier.weight(1f).fillMaxWidth().clipToBounds().onSizeChanged {
                    with(density) {
                        planner.width = it.width.toDp().value.toDouble()
                        planner.height = it.height.toDp().value.toDouble()
                    }
                    // Frame the plan when the screen first shows.
                    if (!fitted && it.width > 0) {
                        planner.fit()
                        fitted = true
                    }
                },
            ) {
                AndroidView(
                    factory = { AreaMapView(it, session, planner, model.lots) }, Modifier.fillMaxSize(),
                    update = { it.refresh() })
                val map = session.map
                if (draft == null && map != null && map.snapshot.tiles[0] == 1f) {
                    Row(
                        Modifier.align(Alignment.TopStart).padding(8.dp).defaultMinSize(minHeight = 44.dp)
                            .background(paper, CircleShape)
                            .clickable(!planner.applying, role = Role.Button) {
                                // The land sheet opens over the play map, as on iOS.
                                session.stopDrawing()
                                showLand(model.progress, model.sheets)
                            }.padding(horizontal = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        GlyphImage(ProgressGlyphs.TILES, size = 18.dp)
                        BasicText("Map tiles · ${map.landSummary}", style = heading, maxLines = 1)
                    }
                }
                Box(
                    Modifier.align(Alignment.TopEnd).padding(8.dp).size(44.dp).background(paper, CircleShape)
                        .clickable(!stroking && !planner.applying, role = Role.Button) { planner.fit() }
                        .semantics { contentDescription = "Fit all areas" },
                    contentAlignment = Alignment.Center,
                ) {
                    GlyphImage(Glyph.SCOPE)
                }
                AreaHint(hint(planner, report, draft), Modifier.align(Alignment.BottomCenter))
            }
            if (draft != null) {
                Brushes(session, draft, enabled = !stroking && !planner.applying)
            } else {
                Actions(planner, report, enabled = !planner.applying)
            }
        }
        if (planner.applying) {
            BasicText(
                "Saving…",
                Modifier.align(Alignment.Center).background(paper, CircleShape).padding(horizontal = 16.dp, vertical = 10.dp),
                style = heading)
        }
    } }
    planner.problem?.let { problem ->
        TownDialog("Towns & districts", { planner.problem = null }, problem) {
            DialogButton("OK", primary = true) { planner.problem = null }
        }
    }
}

private fun hint(planner: AreaPlanner, report: AreaReport, draft: AreaDraft?): String {
    if (draft != null) return draft.hint
    val selected = planner.selected ?: return "Paint borders to compare jobs and visits. Build homes and roads to grow."
    val row = report.region.firstOrNull { it.id == selected }
    return if (row != null) "${row.residents} residents · Report shows jobs and visits" else "District report · Gold dots mark open markets"
}

@Composable
private fun AreaHint(text: String, modifier: Modifier) {
    BasicText(
        text,
        modifier.padding(6.dp).widthIn(max = 420.dp).background(paper, CircleShape)
            .padding(horizontal = 12.dp, vertical = 6.dp),
        style = caption.copy(fontWeight = heading.fontWeight, textAlign = TextAlign.Center),
        maxLines = 2)
}

// Cancel, the name and Save while painting. Done, the area picker and the
// report otherwise.
@Composable
private fun AreaHeader(model: PlayModel, planner: AreaPlanner, report: AreaReport, enabled: Boolean, details: () -> Unit) {
    val session = model.session
    val draft = planner.draft
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 3.dp).defaultMinSize(minHeight = 50.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (draft != null) {
            AreaButton("Cancel", enabled = enabled) { planner.draft = null }
            Column(
                Modifier.weight(1f, fill = false).padding(horizontal = 8.dp).defaultMinSize(minHeight = 44.dp)
                    .clickable(enabled, role = Role.Button, onClick = details),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                    GlyphImage(AreaGlyphs.PENCIL, size = 16.dp)
                    BasicText(draft.area.name.ifEmpty { "Name" }, style = heading, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                BasicText("Name & market", style = caption, maxLines = 1)
            }
            val canSave = draft.area.cells.isNotEmpty() && draft.plan(report).areas != report.areas
            BasicText(
                "Save",
                Modifier.defaultMinSize(minWidth = 62.dp, minHeight = 44.dp).alpha(if (canSave) 1f else 0.45f)
                    .background(sun, CircleShape)
                    .clickable(enabled && canSave, role = Role.Button) { planner.apply() }
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                style = heading.copy(textAlign = TextAlign.Center))
        } else {
            AreaButton("Done", enabled = enabled) {
                session.cue(Cue.CLOSE)
                session.stopDrawing()
            }
            val area = planner.selection
            if (area != null) {
                val options = report.areas.filter { it.parent == 0L }.flatMap { town ->
                    listOf(town) + report.areas.filter { it.parent == town.id }
                }.map { option ->
                    (if (option.parent == 0L) "" else "↳ ") + option.name to {
                        planner.selected = option.id
                        planner.fit(only = option.id)
                    }
                }
                AreaMenu(options, enabled, "Choose an area", area.name, Modifier.weight(1f, fill = false).padding(horizontal = 8.dp)) {
                    BasicText(area.name, Modifier.weight(1f, fill = false), style = heading, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    GlyphImage(AreaGlyphs.CHEVRON_DOWN, size = 14.dp)
                }
                Row(
                    Modifier.defaultMinSize(minHeight = 44.dp).clickable(enabled, role = Role.Button, onClick = details)
                        .clearAndSetSemantics { contentDescription = "Regional report, markets and area statistics" },
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphImage(AreaGlyphs.INFO, size = 18.dp)
                    BasicText("Report", style = heading, maxLines = 1)
                }
            } else {
                BasicText("Towns & districts", Modifier.weight(1f, fill = false).padding(horizontal = 8.dp), style = heading, maxLines = 1)
                // Keep the title in the middle.
                if (report.plan != null) {
                    AreaButton("Plan", Modifier.semantics { contentDescription = "Plan a second town" }, enabled, action = details)
                } else {
                    Spacer(Modifier.size(44.dp))
                }
            }
        }
    }
}

// New town, and for a selected area New district and Edit.
@Composable
private fun Actions(planner: AreaPlanner, report: AreaReport, enabled: Boolean) {
    Row(
        Modifier.fillMaxWidth().padding(6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        AreaButton("New town", fill = true, enabled = enabled) { planner.draft = AreaDraft(report, parent = 0) }
        val area = planner.selection ?: return@Row
        if (area.parent == 0L) {
            AreaButton("New district", enabled = enabled) { planner.draft = AreaDraft(report, parent = area.id) }
        }
        AreaButton("Edit", enabled = enabled) { planner.draft = AreaDraft(report, area.parent, existing = area) }
    }
}

// Undo of one stroke, Paint, Erase and Pan, and the brush size.
@Composable
private fun Brushes(session: Session, draft: AreaDraft, enabled: Boolean) {
    Row(
        Modifier.widthIn(max = 420.dp).fillMaxWidth().padding(5.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val undo = enabled && draft.canUndo
        Box(
            Modifier.size(44.dp).alpha(if (draft.canUndo) 1f else 0.35f)
                .clickable(undo, role = Role.Button) {
                    draft.undo()
                    session.cue(Cue.UNDO)
                }.semantics { contentDescription = "Undo stroke" },
            contentAlignment = Alignment.Center,
        ) {
            GlyphImage(Glyph.UNDO)
        }
        for (mode in AreaDraft.Mode.entries) {
            val on = mode == draft.mode
            BasicText(
                mode.title,
                Modifier.weight(1f).defaultMinSize(minWidth = 44.dp, minHeight = 44.dp)
                    .background(if (on) sun else paper, CircleShape)
                    .clickable(enabled, role = Role.Button) { draft.mode = mode }
                    .semantics { selected = on }
                    .padding(vertical = 12.dp),
                style = heading.copy(textAlign = TextAlign.Center),
                maxLines = 1)
        }
        val brushes = AreaDraft.Brush.entries.map { brush ->
            brush.title to {
                draft.brush = brush
                if (draft.mode == AreaDraft.Mode.PAN) draft.mode = AreaDraft.Mode.PAINT
            }
        }
        AreaMenu(brushes, enabled, "Brush size", draft.brush.title, Modifier.widthIn(min = 76.dp), above = true) {
            BasicText(draft.brush.title, style = heading, maxLines = 1)
            GlyphImage(AreaGlyphs.CHEVRON_UP, size = 12.dp)
        }
    }
}

// A button of words, as the iOS planner's buttons. A filled one sits on
// yellow.
@Composable
private fun AreaButton(
    title: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    fill: Boolean = false,
    action: () -> Unit,
) {
    BasicText(
        title,
        modifier.defaultMinSize(minWidth = 44.dp, minHeight = 44.dp).alpha(if (enabled) 1f else 0.55f)
            .background(if (fill) sun else paper, CircleShape)
            .clickable(enabled, role = Role.Button, onClick = action)
            .padding(horizontal = 10.dp, vertical = 12.dp),
        style = heading.copy(textAlign = TextAlign.Center),
        maxLines = 1)
}

// A button that opens a short list of choices, as an iOS Menu. `above`
// opens it upwards, for a bar at the bottom.
@Composable
internal fun AreaMenu(
    options: List<Pair<String, () -> Unit>>,
    enabled: Boolean,
    name: String,
    value: String,
    modifier: Modifier = Modifier,
    above: Boolean = false,
    label: @Composable RowScope.() -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        Row(
            Modifier.defaultMinSize(minHeight = 44.dp).clickable(enabled, role = Role.DropdownList) { open = true }
                .clearAndSetSemantics {
                    contentDescription = name
                    stateDescription = value
                }.padding(horizontal = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically,
            content = label,
        )
        if (open) {
            Popup(
                alignment = if (above) Alignment.BottomEnd else Alignment.TopStart,
                onDismissRequest = { open = false },
                properties = PopupProperties(focusable = true),
            ) {
                val shape = RoundedCornerShape(14.dp)
                Column(
                    Modifier.widthIn(min = 180.dp, max = 300.dp).heightIn(max = 360.dp)
                        .shadow(8.dp, shape, ambientColor = ink, spotColor = ink).background(paper, shape)
                        .verticalScroll(rememberScrollState()).padding(vertical = 6.dp),
                ) {
                    for ((title, choose) in options) {
                        BasicText(
                            title,
                            Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                                .clickable(role = Role.Button) {
                                    open = false
                                    choose()
                                }.padding(horizontal = 16.dp, vertical = 12.dp),
                            style = heading.copy(fontSize = 16.sp,
                                fontWeight = if (title == value) heading.fontWeight else reportBody.fontWeight),
                            maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }
}

// The name, speciality and totals of the draft, or the report of the
// selected area.
private fun showAreaDetails(model: PlayModel, planner: AreaPlanner) =
    model.sheets.show(tall = true) { AreaDetails(planner, model.sheets::close) }
