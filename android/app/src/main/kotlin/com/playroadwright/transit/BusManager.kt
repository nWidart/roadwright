package com.playroadwright.transit

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.transit.BusLine
import com.playroadwright.game.transit.BusStop
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.Transit
import com.playroadwright.game.transit.Transit.Page
import com.playroadwright.game.transit.Transit.Request
import com.playroadwright.game.transit.buses
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.map.paint
import com.playroadwright.progression.ReportHeader
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportCard
import com.playroadwright.progression.reportFootnote
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.towns.CapsuleAction
import com.playroadwright.towns.DialogButton
import com.playroadwright.towns.TextInput
import com.playroadwright.towns.TownDialog
import com.playroadwright.towns.danger
import uniffi.roadwright_native.BusEdit

// The sheet of the bus tool: the lines and stops, a line, a stop, or the
// review of a draft. Ported from the iOS BusManager.
@Composable
internal fun BusManager(tool: BusTool, session: Session) {
    val transit = tool.transit
    val page = transit.page ?: return
    val title = when (page) {
        is Page.Line -> transit.line(page.id)?.name ?: "Line"
        is Page.Stop -> transit.stop(page.id)?.name ?: "Stop"
        Page.Service -> "Review route"
        Page.Manager -> "Buses"
    }
    Box {
        Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 6.dp)) {
            // The top of the sheet is a bar: its text stops growing as the
            // bars do, and a long name gives way to Back and Close.
            BarText {
                Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) {
                        when (page) {
                            Page.Manager -> {}
                            Page.Service -> BusLink("Back", action = tool::closePage)
                            else -> BusLink("Back") { session.buses(Request.Inspect(Page.Manager)) }
                        }
                    }
                    BasicText(
                        title, Modifier.widthIn(max = 200.dp).semantics { heading() },
                        style = heading.copy(fontSize = 17.sp), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                        if (page != Page.Service) BusLink("Close", action = tool::closePage)
                    }
                }
            }
            Column(
                Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                when (page) {
                    Page.Manager -> ManagerPage(tool, session, transit)
                    is Page.Line -> transit.line(page.id)?.let { LineDetails(tool, session, transit, it) }
                    is Page.Stop -> transit.stop(page.id)?.let { StopDetails(tool, session, transit, it) }
                    Page.Service -> transit.draft?.let { BusService(tool, transit, it) }
                }
            }
            val budget = transit.budget
            val draft = transit.draft
            if (page == Page.Service && draft != null && budget != null) BusPurchase(session, transit, draft, budget)
            transit.problem?.let {
                BasicText(
                    it, Modifier.fillMaxWidth().padding(vertical = 12.dp),
                    style = heading.copy(color = danger, textAlign = TextAlign.Center))
            }
        }
        // Nothing takes a touch while the tool asks Rust.
        if (tool.busy) {
            Box(Modifier.matchParentSize().pointerInput(Unit) {
                awaitPointerEventScope { while (true) awaitPointerEvent().changes.forEach { it.consume() } }
            })
        }
    }
}

@Composable
private fun ManagerPage(tool: BusTool, session: Session, transit: Transit) {
    BusSection {
        CapsuleAction("New line", Modifier.fillMaxWidth(), glyph = Glyph.TRANSIT_PLUS) { tool.startLine() }
        BusAction("Place a stop", Glyph.TRANSIT_PIN, action = tool::placeStop)
        if (transit.lines.isEmpty()) {
            BasicText("Tap streets in order to draw a line. Stops can be shared across lines.", style = reportFootnote)
        }
    }
    transit.budget?.let { budget ->
        BusSection("Fleet · ${budget.running} in service · ${budget.available} available") {
            for (line in transit.lines) {
                Row(
                    Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
                        .clickable(role = Role.Button) { session.buses(Request.Inspect(Page.Line(line.id))) },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    GlyphImage(Glyph.TRANSIT_BUS, colour = Color(line.paintColour))
                    Column(Modifier.weight(1f)) {
                        BasicText(line.name, style = heading)
                        BasicText("${line.status} · ${line.stops.size} stops", style = caption)
                    }
                    GlyphImage(Glyph.BACK, Modifier.rotate(180f), size = 14.dp)
                }
            }
            if (!budget.free) ReportRow("Cash", dollars(budget.cash, signed = false))
        }
    }
    if (transit.stops.isNotEmpty()) {
        BusSection("Stops") {
            for (stop in transit.stops) {
                BusAction(stop.name) { session.buses(Request.Inspect(Page.Stop(stop.id))) }
            }
        }
    }
}

// The clock changes every step, so only this row reads it.
@Composable
private fun ArrivalsHeader(session: Session) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) { ReportHeader("Arrivals · ${session.status?.clock.orEmpty()}") }
        BusLink(if (session.playing) "Pause" else "Play") { session.playing = !session.playing }
    }
}

@Composable
private fun StopDetails(tool: BusTool, session: Session, transit: Transit, stop: BusStop) {
    val lines = transit.lines.filter { stop.pos in it.stops }
    var name by rememberSaveable(stop.id) { mutableStateOf(stop.name) }
    var remove by rememberSaveable(stop.id) { mutableStateOf(false) }
    BusSection {
        ArrivalsHeader(session)
        if (transit.arrivals.isEmpty()) BasicText("No buses due", style = reportBody)
        for (visit in transit.arrivals) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                ReportRow(visit.towards, visit.estimate, style = reportBody.copy(fontWeight = FontWeight.Bold))
                val line = transit.line(visit.line)
                if (line != null && visit.bus in line.buses.indices) {
                    BasicText("${line.name} · ${line.buses[visit.bus].load}/${line.seats} seats taken", style = reportBody)
                }
                for (destination in visit.queue) {
                    BasicText("${destination.count} waiting for ${destination.name}", style = caption)
                }
            }
        }
    }
    BusSection {
        BusAction("Show on map") {
            session.camera = Camera(stop.pos.x, stop.pos.y, maxOf(1.5, session.camera?.zoom ?: 1.0))
            tool.closePage()
        }
        BusAction("Start line here") { tool.startLine(from = stop) }
        for (line in lines) BusAction(line.name) { session.buses(Request.Inspect(Page.Line(line.id))) }
        ReportRow("Transfers", "${stop.transfers}")
    }
    BusSection("Stop name") {
        TextInput(name, { name = it }, "Stop name")
        BusAction("Rename", enabled = name != stop.name) { session.buses(Request.Change(BusEdit.RenameStop(stop.id, name))) }
        if (lines.isEmpty()) {
            BusAction("Remove stop", destructive = true) { remove = true }
        }
    }
    if (remove) {
        TownDialog("Remove this stop?", { remove = false }) {
            DialogButton("Cancel") { remove = false }
            DialogButton("Remove stop", destructive = true) {
                remove = false
                session.buses(Request.Change(BusEdit.RemoveStop(stop.id)))
            }
        }
    }
}

@Composable
private fun LineDetails(tool: BusTool, session: Session, transit: Transit, line: BusLine) {
    var name by rememberSaveable(line.id) { mutableStateOf(line.name) }
    var tint by rememberSaveable(line.id) { mutableIntStateOf(line.tint) }
    var remove by rememberSaveable(line.id) { mutableStateOf(false) }
    BusSection {
        ReportRow(line.status, "${line.buses.size} assigned")
        BusAction("Show route") {
            line.stops.firstOrNull()?.let { session.camera = Camera(it.x, it.y, maxOf(1.0, session.camera?.zoom ?: 1.0)) }
            tool.closePage()
        }
        BusAction("Edit stops") { tool.startLine(line) }
        BusAction("Fleet and schedule") {
            tool.startLine(line)
            tool.review()
        }
        val budget = transit.budget
        if (line.paused && budget != null && !budget.free) {
            val cost = maxOf(0, line.buses.size - budget.available) * budget.price
            ReportRow("Purchase on resume", dollars(cost, signed = false))
        }
        BusAction(if (line.paused) "Resume service" else "Pause service") {
            session.buses(Request.Change(BusEdit.Pause(line.id, !line.paused)))
        }
    }
    BusSection("Stops") {
        for ((i, point) in line.stops.withIndex()) {
            val stop = transit.stop(point) ?: continue
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                    .clickable(role = Role.Button) { session.buses(Request.Inspect(Page.Stop(stop.id))) },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ReportRow("${i + 1}. ${stop.name}", "${line.waiting.getOrElse(i) { 0 }} waiting")
            }
        }
    }
    BusSection("Fleet") {
        for ((i, vehicle) in line.buses.withIndex()) {
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) {
                    session.camera = Camera(vehicle.pos.x, vehicle.pos.y, maxOf(2.0, session.camera?.zoom ?: 1.0))
                    tool.closePage()
                },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ReportRow("Bus ${i + 1}", "${vehicle.load}/${line.seats} · Next stop ${vehicle.next + 1}")
            }
        }
        if (!line.paused && line.buses.size > 1) {
            for (other in transit.lines) {
                if (other.id == line.id || other.paused || other.broken || other.buses.size >= 6) continue
                BusAction("Move one bus to ${other.name}") {
                    session.buses(Request.Change(BusEdit.Transfer(line.id, other.id)))
                }
            }
        }
    }
    BusPerformance(transit.history)
    BusSection("Line details") {
        TextInput(name, { name = it }, "Line name")
        BusColours(tint) { tint = it }
        BusAction("Save details", enabled = name != line.name || tint != line.tint) {
            session.buses(Request.Change(BusEdit.Label(line.id, name, tint.toUByte())))
        }
        BusAction("Remove line", destructive = true) { remove = true }
    }
    if (remove) {
        TownDialog("Remove this line and keep its stops?", { remove = false }) {
            DialogButton("Cancel") { remove = false }
            DialogButton("Remove line", destructive = true) {
                remove = false
                session.buses(Request.Change(BusEdit.RemoveLine(line.id)))
            }
        }
    }
}

// The colour of a line: one dot for each, named for a screen reader.
@Composable
private fun BusColours(tint: Int, choose: (Int) -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        for ((i, rgb) in transitColours.withIndex()) {
            Box(
                Modifier.size(40.dp).selectable(i == tint, role = Role.RadioButton) { choose(i) }
                    .semantics { contentDescription = transitColourNames[i] },
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    Modifier.size(28.dp).background(Color(paint(rgb)), CircleShape)
                        .then(if (i == tint) Modifier.border(3.dp, ink, CircleShape) else Modifier))
            }
        }
    }
}

// A card of rows with a heading, as a section of an iOS list.
@Composable
internal fun BusSection(title: String? = null, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        title?.let { ReportHeader(it) }
        content()
    }
}

// A row that does one thing, as a button in an iOS list.
@Composable
internal fun BusAction(
    title: String,
    glyph: Glyph? = null,
    enabled: Boolean = true,
    destructive: Boolean = false,
    action: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).clickable(enabled, role = Role.Button, onClick = action)
            .alpha(if (enabled) 1f else 0.45f),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        glyph?.let { GlyphImage(it, size = 18.dp) }
        BasicText(title, style = reportBody.copy(color = if (destructive) danger else ink, fontWeight = FontWeight.Bold))
    }
}

// Words that act, at the top of the sheet.
@Composable
internal fun BusLink(title: String, action: () -> Unit) {
    BasicText(
        title,
        Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button, onClick = action)
            .padding(horizontal = 4.dp, vertical = 12.dp),
        style = heading)
}
