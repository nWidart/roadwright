package com.playroadwright.transit

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.transit.BusStop
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.Transit
import com.playroadwright.game.transit.Transit.Page
import com.playroadwright.game.transit.Transit.Request
import com.playroadwright.game.transit.buses
import com.playroadwright.progression.ReportHeader
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportFootnote
import com.playroadwright.shared.Glyph
import com.playroadwright.towns.DialogButton
import com.playroadwright.towns.TextInput
import com.playroadwright.towns.TownDialog
import uniffi.roadwright_native.BusEdit
import uniffi.roadwright_native.BusStopBoard

// One stop: the next buses, why a line does not come, and who waits.
@Composable
internal fun BusStopPage(tool: BusTool, session: Session, transit: Transit, stop: BusStop) {
    val board = transit.board ?: return
    val lines = transit.lines.filter { stop.pos in it.stops }
    var name by rememberSaveable(stop.id) { mutableStateOf(stop.name) }
    var remove by rememberSaveable(stop.id) { mutableStateOf(false) }
    BusSection {
        ArrivalsHeader(session)
        if (board.unassigned.isNotEmpty()) BasicText(board.unassigned, style = reportBody)
        Arrivals(transit, board)
    }
    if (lines.isNotEmpty()) {
        BusSection {
            ReportRow(board.waiting, board.transfers, style = reportBody.copy(fontWeight = FontWeight.Bold))
            for (visit in board.arrivals) {
                for (queue in visit.queue) {
                    Row(
                        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        transit.line(visit.line)?.let { LineBadge(it) }
                        ReportRow("To ${queue.to}", "${queue.waiting}", Modifier.weight(1f))
                    }
                }
            }
        }
    }
    BusSection {
        BusAction("Show on map", Glyph.SCOPE) {
            session.showStop(stop.pos)
            tool.closePage()
        }
        BusAction("Start line here", Glyph.TRANSIT_PLUS) { tool.startLine(from = stop) }
        for (line in lines) {
            BusAction(line.name, Glyph.TRANSIT_BUS) { session.buses(Request.Inspect(Page.Line(line.id))) }
        }
    }
    BusSection("Stop name") {
        TextInput(name, { name = it.take(BUS_NAME) }, "Stop name", Modifier.busField())
        BusAction("Rename", enabled = name.isNotBlank() && name != stop.name) {
            session.buses(Request.Change(BusEdit.RenameStop(stop.id, name)))
        }
        BusAction("Remove stop", Glyph.TRASH, enabled = lines.isEmpty(), destructive = true) { remove = true }
        BasicText(
            if (lines.isEmpty()) "Available for any line." else "Remove from all lines first.", style = reportFootnote)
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

// Each line at the stop with its next bus, or the reason that none comes.
@Composable
private fun Arrivals(transit: Transit, board: BusStopBoard) {
    @Composable
    fun Visit(line: UInt, content: @Composable () -> Unit) = Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        transit.line(line)?.let { LineBadge(it) }
        Column(Modifier.weight(1f)) { content() }
    }
    for (visit in board.arrivals) {
        Visit(visit.line) {
            ReportRow(
                "To ${visit.towards}", if (visit.starts) "Starts ${visit.time}" else visit.time,
                style = reportBody.copy(fontWeight = FontWeight.Bold))
            BasicText("${visit.bus} · ${visit.seats} aboard", style = caption)
        }
    }
    for (line in board.idle) Visit(line.line) { ReportRow(line.name, line.reason) }
}

// The clock changes every step, so only this row reads it.
@Composable
private fun ArrivalsHeader(session: Session) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) { ReportHeader("Next arrivals · ${session.status?.clock.orEmpty()}") }
        BusLink(if (session.playing) "Pause" else "Play") { session.playing = !session.playing }
    }
}
