package com.playroadwright.transit

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.buildings.COPY
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.viewing
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.transit.BusLine
import com.playroadwright.game.transit.BusSteps
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.Transit
import com.playroadwright.game.transit.Transit.Page
import com.playroadwright.game.transit.Transit.Request
import com.playroadwright.game.transit.buses
import com.playroadwright.game.transit.tint
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.map.paint
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.ReportToggle
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportFootnote
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.windowHeight
import com.playroadwright.shared.windowWidth
import com.playroadwright.towns.CapsuleAction
import com.playroadwright.towns.CapsuleRow
import com.playroadwright.towns.DialogButton
import com.playroadwright.towns.TextInput
import com.playroadwright.towns.TownDialog
import com.playroadwright.towns.danger
import uniffi.roadwright_native.BusEdit
import uniffi.roadwright_native.BusLineNotes

// The longest name of a line or a stop.
internal const val BUS_NAME = 32

// One line: how it runs now, its buses and its stops.
@Composable
internal fun BusLinePage(tool: BusTool, session: Session, transit: Transit, line: BusLine) {
    val about = transit.about ?: return
    val fit = routeFit()
    BusSection {
        BasicText(about.status, style = reportBody.copy(fontWeight = FontWeight.Bold))
        if (about.problem.isNotEmpty()) BusError(about.problem)
        if (about.unfunded.isNotEmpty()) BusError(about.unfunded)
        BusFigures(listOf("On board" to line.aboard, "Waiting" to line.waiting.sum(), "Completed" to line.completed))
        CapsuleRow { modifier ->
            CapsuleAction("Edit stops", modifier) { tool.startLine(line) }
            CapsuleAction("Performance", modifier, primary = false) {
                session.buses(Request.Inspect(Page.Performance(line.id)))
            }
        }
        BusAction("Show on map", Glyph.SCOPE) {
            transit.frame(line.id)?.let { session.camera = fit(it) }
            tool.closePage()
        }
        if (transit.lines.size > 1) ReportToggle("Show only this line", transit.solo, tool::showAlone)
    }
    Fleet(tool, session, transit, line, about)
    Stops(session, transit, line, about)
    BusSection("Route") {
        ReportRow("Round trip", about.roundTrip)
        ReportRow("Direct reach", about.directReach)
        ReportRow("Reach with one change", about.transferReach)
        ReportRow("Seats occupied now", "${line.aboard} / ${line.seats * line.buses.size}")
    }
    Label(session, line)
    LineControls(tool, session, line, about)
}

// Big figures over their names, side by side.
@Composable
private fun BusFigures(figures: List<Pair<String, Int>>) {
    Row(Modifier.fillMaxWidth()) {
        for ((name, value) in figures) {
            Column(Modifier.weight(1f).semantics(mergeDescendants = true) {}) {
                BasicText("$value", style = heading.copy(fontSize = 20.sp))
                BasicText(name, style = caption)
            }
        }
    }
}

@Composable
private fun Fleet(tool: BusTool, session: Session, transit: Transit, line: BusLine, about: BusLineNotes) {
    BusSection("Fleet") {
        BasicText(about.service, style = reportBody.copy(fontWeight = FontWeight.Bold))
        ReportRow("Town fleet", about.townFleet)
        if (about.money.isNotEmpty()) ReportRow("This line", about.money)
        BusAction("Fleet and schedule", Glyph.TRANSIT_CLOCK) {
            tool.startLine(line)
            tool.review()
        }
        for ((i, state) in about.buses.withIndex()) {
            val vehicle = line.buses.getOrNull(i) ?: continue
            val parked = state == OFF_DUTY
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).clickable(!parked, role = Role.Button) {
                    session.camera = Camera(vehicle.pos.x, vehicle.pos.y, maxOf(2.0, session.camera?.zoom ?: 1.0))
                    tool.closePage()
                }.alpha(if (parked) 0.6f else 1f),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ReportRow("Bus ${i + 1}", "$state · ${vehicle.load} / ${line.seats}")
            }
        }
        val spare = line.buses.lastOrNull()?.takeIf { !line.paused && line.buses.size > 1 }
        val targets = transit.lines.filter {
            it.id != line.id && !it.paused && !it.broken && it.buses.size < BusSteps.MOST
        }
        if (spare == null || targets.isEmpty()) {
            BasicText(about.tip, style = reportFootnote)
        } else {
            // The last bus moves, and only with nobody on it.
            val number = line.buses.size
            for (other in targets) {
                BusAction("Move Bus $number to ${other.name}", enabled = spare.load == 0) {
                    session.buses(Request.Change(BusEdit.Transfer(line.id, other.id)))
                }
            }
            if (spare.load > 0) BasicText("Wait for Bus $number to empty before moving it.", style = reportFootnote)
        }
    }
}

// What Rust calls a bus that waits for its next hours.
private const val OFF_DUTY = "Off duty"

@Composable
private fun Stops(session: Session, transit: Transit, line: BusLine, about: BusLineNotes) {
    BusSection("Stops") {
        for ((i, point) in line.stops.withIndex()) {
            val stop = transit.stop(point) ?: continue
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                    .clickable(role = Role.Button) { session.buses(Request.Inspect(Page.Stop(stop.id))) },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val time = about.times.getOrNull(i).orEmpty()
                val waiting = "${line.waiting.getOrElse(i) { 0 }} waiting"
                ReportRow("${i + 1}. ${stop.name}", if (time.isEmpty()) waiting else "$time · $waiting")
            }
            for (other in transit.lines) {
                if (other.id == line.id || point !in other.stops) continue
                val state = if (other.paused) " · Paused" else if (other.broken) " · No route" else ""
                Row(
                    Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                        .clickable(role = Role.Button) { session.buses(Request.Inspect(Page.Line(other.id))) }
                        .semantics { contentDescription = "Change to ${other.name}$state" },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                ) {
                    BasicText("↔ ${other.name}$state", style = reportFootnote)
                    LineBadge(other)
                }
            }
        }
        BasicText("Estimated time from stop 1. Buses return in reverse order.", style = reportFootnote)
    }
}

@Composable
private fun Label(session: Session, line: BusLine) {
    var name by rememberSaveable(line.id, line.name) { mutableStateOf(line.name) }
    var tint by rememberSaveable(line.id, line.tint) { mutableIntStateOf(line.tint) }
    BusSection("Name and colour") {
        TextInput(name, { name = it.take(BUS_NAME) }, "Line name", Modifier.busField())
        BusColours(tint) { tint = it }
        BusAction("Save details", enabled = name.isNotBlank() && (name != line.name || tint != line.tint)) {
            session.buses(Request.Change(BusEdit.Label(line.id, name, tint.toUByte())))
        }
    }
}

private enum class Ask { PAUSE, RESUME, DELETE }

// Pausing, buying buses to resume and deleting each ask first.
@Composable
private fun LineControls(tool: BusTool, session: Session, line: BusLine, about: BusLineNotes) {
    var ask by rememberSaveable(line.id, line.paused) { mutableStateOf<Ask?>(null) }
    fun pause(on: Boolean) = session.buses(Request.Change(BusEdit.Pause(line.id, on)))
    BusSection {
        if (about.resume.isNotEmpty()) {
            BasicText(about.resume, style = reportFootnote.copy(color = if (about.short) danger else ink))
        }
        if (line.paused) {
            BusAction("Resume line", Glyph.TRANSIT_BUS, enabled = !about.short) {
                if (about.resumeQuestion.isEmpty()) pause(false) else ask = Ask.RESUME
            }
        } else {
            BusAction("Pause line", Glyph.TRANSIT_PAUSE) { ask = Ask.PAUSE }
        }
        BusAction("Copy line", Glyph.COPY) { tool.copyLine(line) }
        BusAction("Delete line", Glyph.TRASH, destructive = true) { ask = Ask.DELETE }
    }
    val asked = ask ?: return
    fun close() {
        ask = null
    }
    val question = when (asked) {
        Ask.PAUSE -> about.pauseQuestion
        Ask.RESUME -> about.resumeQuestion
        Ask.DELETE -> about.deleteQuestion
    }
    TownDialog(question, ::close) {
        DialogButton("Cancel", action = ::close)
        when (asked) {
            Ask.PAUSE -> DialogButton("Confirm pause", destructive = true) {
                close()
                pause(true)
            }
            Ask.RESUME -> DialogButton("Confirm purchase", primary = true, enabled = !about.short) {
                close()
                pause(false)
            }
            Ask.DELETE -> DialogButton("Confirm deletion", destructive = true) {
                close()
                session.buses(Request.Change(BusEdit.RemoveLine(line.id)))
            }
        }
    }
}

// The colour of a line: one dot for each, named for a screen reader.
@Composable
internal fun BusColours(tint: Int, choose: (Int) -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        for ((i, rgb) in transitColours.withIndex()) {
            Box(
                Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
                    .selectable(i == tint, role = Role.RadioButton) { choose(i) }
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

// The camera that shows all of a route between the bars.
@Composable
internal fun routeFit(): (Bounds) -> Camera {
    val width = windowWidth().value.toDouble()
    val height = windowHeight().value.toDouble()
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val insets = WindowInsets.safeDrawing
    val scale = density.density
    val room = Bounds(
        insets.getLeft(density, direction) / scale + 24.0, insets.getTop(density) / scale + 72.0,
        width - insets.getRight(density, direction) / scale - 24.0,
        // `viewing` leaves room for the play bar. The bus bar has the clock
        // and a line of words above it.
        height - insets.getBottom(density) / scale - 90.0)
    return { frame -> Camera.viewing(null, frame, null, width, height, room) }
}

// Bring a stop to the middle of the map, close enough to see it.
internal fun Session.showStop(at: Point) {
    camera = Camera(at.x, at.y, maxOf(1.5, camera?.zoom ?: 1.0))
}
