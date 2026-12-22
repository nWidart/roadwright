package com.playroadwright.transit

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.map.Point
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.Transit.Page
import com.playroadwright.game.transit.Transit.Request
import com.playroadwright.game.transit.buses
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.progression.ReportDisclosure
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportFootnote
import com.playroadwright.sun
import com.playroadwright.towns.danger
import uniffi.roadwright_native.BusReport
import uniffi.roadwright_native.BusReportDay

// How a line did, day by day: money, six charts and the stops that need
// more room. Rust words all of it.
@Composable
internal fun BusPerformance(tool: BusTool, session: Session, report: BusReport) {
    // Null for today, so the page moves on to the next day at midnight.
    var chosen by rememberSaveable { mutableStateOf<Int?>(null) }
    val today = report.days.lastIndex
    val shown = report.days.indexOfFirst { it.day.toInt() == chosen }.takeIf { it >= 0 } ?: today
    val day = report.days.getOrNull(shown) ?: return
    fun choose(i: Int) {
        chosen = report.days[i].day.toInt().takeIf { i < today }
    }
    BusSection("Performance") {
        BasicText(report.summary, style = reportFootnote)
        if (today > 0) BusStepper(day.title, shown, report.days.indices, "${day.day}", ::choose)
        for ((i, sum) in day.money.withIndex()) {
            if (i < day.money.lastIndex) ReportRow(sum.title, sum.value)
            else ReportRow(
                sum.title, sum.value,
                style = reportBody.copy(fontWeight = FontWeight.Bold, color = if (sum.loss) danger else ink))
        }
        for (note in listOf(day.moneyNote, day.trips, report.rules)) {
            if (note.isNotEmpty()) BasicText(note, style = reportFootnote)
        }
    }
    for (i in day.figures.indices) Chart(report.days, i, shown, ::choose)
    BasicText(day.recording, style = reportFootnote)
    BusSection("Stop pressure · Day ${day.day}") {
        if (day.noPressure.isNotEmpty()) BasicText(day.noPressure, style = reportBody)
        for (stop in day.pressure) {
            Row(
                Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                StopNumber(stop.number.toInt())
                Column(Modifier.weight(1f)) {
                    BasicText(stop.name, style = heading)
                    BasicText(stop.detail, style = reportFootnote)
                }
                BusLink("Find stop") {
                    session.showStop(Point(stop.x.toDouble(), stop.y.toDouble()))
                    tool.closePage()
                }
            }
        }
    }
    BusSection {
        ReportDisclosure({ BasicText("How we count", this, style = reportBody.copy(fontWeight = FontWeight.Bold)) }) {
            for (text in report.guide) BasicText(text, style = reportFootnote)
        }
    }
}

// The place of a stop on its line, as the map numbers it.
@Composable
internal fun StopNumber(number: Int) = BarText {
    Box(Modifier.size(26.dp).background(sun, CircleShape), contentAlignment = Alignment.Center) {
        BasicText("$number", style = caption.copy(fontWeight = FontWeight.Bold))
    }
}

// One measure: its figure for the chosen day, over a bar for each day.
@Composable
private fun Chart(days: List<BusReportDay>, measure: Int, chosen: Int, choose: (Int) -> Unit) {
    val figure = days[chosen].figures[measure]
    val most = days.maxOf { it.figures[measure].amount ?: 0.0 }.coerceAtLeast(1e-9)
    BusSection(figure.title) {
        BasicText(figure.value, style = heading.copy(fontSize = 22.sp))
        BasicText(figure.caption, style = reportFootnote)
        // The first day has nothing to compare with.
        if (days.size == 1) return@BusSection
        // The bars leave no room for larger figures, so theirs stop growing
        // as those of the bars of the screen do.
        BarText {
            Row(Modifier.fillMaxWidth()) {
                for ((i, day) in days.withIndex()) {
                    val on = i == chosen
                    val bar = day.figures[measure]
                    val words = caption.copy(fontWeight = if (on) FontWeight.Bold else FontWeight.Normal)
                    Column(
                        Modifier.weight(1f).selectable(on, role = Role.Tab) { choose(i) }
                            .clearAndSetSemantics { contentDescription = "${day.title}, ${bar.title}: ${bar.value}" },
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Column(
                            Modifier.height(76.dp), verticalArrangement = Arrangement.Bottom,
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            BasicText(bar.short, style = words, maxLines = 1)
                            Box(
                                Modifier.size(22.dp, maxOf(2.0, 52 * (bar.amount ?: 0.0) / most).dp)
                                    .background(if (on) sun else ink, RoundedCornerShape(topStart = 3.dp, topEnd = 3.dp)))
                        }
                        Box(Modifier.fillMaxWidth().height(1.dp).background(ink.copy(alpha = 0.35f)))
                        BasicText(if (day.partial) "${day.day}*" else "${day.day}", style = words, maxLines = 1)
                    }
                }
            }
        }
    }
}
