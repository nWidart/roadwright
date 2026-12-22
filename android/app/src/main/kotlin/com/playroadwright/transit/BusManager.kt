package com.playroadwright.transit

import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.transit.BusColumn
import com.playroadwright.game.transit.BusLine
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.Transit
import com.playroadwright.game.transit.Transit.Page
import com.playroadwright.game.transit.Transit.Request
import com.playroadwright.game.transit.buses
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.largeFont
import com.playroadwright.progression.ReportHeader
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportCard
import com.playroadwright.progression.reportFootnote
import com.playroadwright.roads.RoadSegments
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.towns.CapsuleAction
import com.playroadwright.towns.DialogButton
import com.playroadwright.towns.TownDialog
import com.playroadwright.towns.danger

// The sheet of the bus tool: the lines and stops, a line and how it did, a
// stop, or the review of a draft.
@Composable
internal fun BusManager(tool: BusTool, session: Session) {
    val transit = tool.transit
    val page = transit.page ?: return
    val title = when (page) {
        is Page.Line -> transit.line(page.id)?.name ?: "Line"
        is Page.Performance -> transit.line(page.id)?.name ?: "Bus performance"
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
                            is Page.Performance -> BusLink("Back") { session.buses(Request.Inspect(Page.Line(page.id))) }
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
            // Each page starts at its top.
            key(page) {
                Column(
                    Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(vertical = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    when (page) {
                        Page.Manager -> ManagerPage(tool, session, transit)
                        is Page.Line -> transit.line(page.id)?.let { BusLinePage(tool, session, transit, it) }
                        is Page.Performance -> transit.report?.let { BusPerformance(tool, session, it) }
                        is Page.Stop -> transit.stop(page.id)?.let { BusStopPage(tool, session, transit, it) }
                        Page.Service -> transit.draft?.let { BusService(tool, session, transit, it) }
                    }
                }
            }
            val draft = transit.draft
            if (page == Page.Service && draft != null) BusPurchase(session, transit, draft)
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
            if (transit.lines.isNotEmpty()) LineList(tool, session, transit)
            if (!budget.free) ReportRow("Cash", dollars(budget.cash, signed = false))
        }
    }
    if (transit.stations.isNotEmpty()) {
        BusSection("Bus stops · ${transit.stations.size}") {
            for (stop in transit.stations) {
                Row(
                    Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
                        .clickable(role = Role.Button) { session.buses(Request.Inspect(Page.Stop(stop.id))) },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Column(Modifier.weight(1f)) {
                        BasicText(stop.name, style = heading)
                        BasicText(stop.status, style = caption)
                    }
                    for (id in stop.lines.take(4)) transit.line(id)?.let { LineBadge(it, alone = true) }
                    if (stop.lines.size > 4) BasicText("+${stop.lines.size - 4}", style = caption)
                }
            }
        }
    }
}

// The lines with their figures, under columns that sort them. Past the font
// size the bars stop at, the figures go below the name.
@Composable
private fun LineList(tool: BusTool, session: Session, transit: Transit) {
    val order = transit.order
    val stacked = largeFont()
    fun arrow(column: BusColumn) = when {
        order.column != column -> ""
        order.up -> " ↑"
        else -> " ↓"
    }
    if (stacked) {
        RoadSegments(
            BusColumn.entries.map { it.title + arrow(it) }, order.column?.ordinal ?: -1, "Sort the lines",
        ) { tool.sort(BusColumn.entries[it]) }
    } else {
        Row(Modifier.fillMaxWidth()) {
            for (column in BusColumn.entries) {
                val name = column == BusColumn.NAME
                Box(
                    (if (name) Modifier.weight(1f) else Modifier.width(COLUMN)).defaultMinSize(minHeight = 44.dp)
                        .clickable(role = Role.Button) { tool.sort(column) }
                        .clearAndSetSemantics {
                            contentDescription = "Sort by ${column.title.lowercase()}"
                            selected = order.column == column
                            if (order.column == column) stateDescription = if (order.up) "Lowest first" else "Highest first"
                        },
                    contentAlignment = if (name) Alignment.CenterStart else Alignment.CenterEnd,
                ) {
                    BasicText(
                        column.title + arrow(column), maxLines = 1,
                        style = caption.copy(fontWeight = if (order.column == column) FontWeight.Bold else FontWeight.Medium))
                }
            }
        }
    }
    for (line in order.sorted(transit.lines)) {
        val figures = BusColumn.entries.drop(1).map { it to it.of(line) }
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
                .clickable(role = Role.Button) { session.buses(Request.Inspect(Page.Line(line.id))) }
                .clearAndSetSemantics {
                    val words = figures.map { (column, value) -> "${column.title} $value" }
                    contentDescription = (listOfNotNull(line.name, line.halt) + words).joinToString(", ")
                },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            LineBadge(line)
            Column(Modifier.weight(1f).padding(horizontal = 8.dp)) {
                BasicText(line.name, style = heading)
                line.halt?.let { BasicText(it, style = caption) }
                if (stacked) {
                    for ((column, value) in figures) BasicText("${column.title} $value", style = caption)
                }
            }
            if (!stacked) {
                for ((_, value) in figures) {
                    BasicText("$value", Modifier.width(COLUMN), style = reportBody.copy(textAlign = TextAlign.End))
                }
            }
        }
    }
}

private val COLUMN = 64.dp

// The number of a line on its colour. A screen reader skips it where words
// beside it name the line, and says the name of the line where it is `alone`.
@Composable
internal fun LineBadge(line: BusLine, alone: Boolean = false) = BarText {
    BasicText(
        "${line.id}",
        Modifier.clearAndSetSemantics { if (alone) contentDescription = line.name }.defaultMinSize(minWidth = 26.dp)
            .background(Color(line.paintColour), RoundedCornerShape(7.dp)).padding(horizontal = 6.dp, vertical = 3.dp),
        style = caption.copy(color = Color.White, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center))
}

// A card of rows with a heading, as a section of an iOS list.
@Composable
internal fun BusSection(title: String? = null, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        title?.let { ReportHeader(it) }
        content()
    }
}

// Something is wrong with the line, the draft or its price.
@Composable
internal fun BusError(text: String) = BasicText(text, style = reportBody.copy(color = danger))

// A question before something happens that costs money or takes away.
@Composable
internal fun BusConfirm(
    question: String,
    button: String,
    close: () -> Unit,
    primary: Boolean = false,
    enabled: Boolean = true,
    action: () -> Unit,
) = TownDialog(question, close) {
    DialogButton("Cancel", action = close)
    DialogButton(button, primary, destructive = !primary, enabled = enabled) {
        close()
        action()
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
        glyph?.let { GlyphImage(it, size = 18.dp, colour = if (destructive) danger else ink) }
        BasicText(title, style = heading.copy(color = if (destructive) danger else ink))
    }
}

// Words that act, at the top of the sheet.
@Composable
internal fun BusLink(title: String, action: () -> Unit) {
    Box(
        Modifier.defaultMinSize(48.dp, 48.dp).clickable(role = Role.Button, onClick = action).padding(horizontal = 4.dp),
        contentAlignment = Alignment.Center,
    ) {
        BasicText(title, style = heading)
    }
}
