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
import uniffi.roadwright_native.BusChart
import uniffi.roadwright_native.BusReport

// How a line did, day by day: money, six charts and the stops that need
// more room. Rust words all of it.
@Composable
internal fun BusPerformance(tool: BusTool, session: Session, line: UInt, report: BusReport) {
    val day = report.days.indexOfFirst { it.day == report.day }
    fun choose(day: UInt) = session.buses(Request.Inspect(Page.Performance(line, day)))
    BusSection("Performance") {
        BasicText(report.summary, style = reportFootnote)
        if (day >= 0 && report.days.size > 1) {
            BusStepper(report.days[day].title, day, report.days.indices, "${report.day}") { choose(report.days[it].day) }
        }
        report.money?.let { money ->
            ReportRow("Fares", money.fares)
            ReportRow("Funding", money.funding)
            ReportRow("Running costs", money.costs)
            ReportRow(
                "Operating result", money.result,
                style = reportBody.copy(fontWeight = FontWeight.Bold, color = if (money.loss) danger else ink))
        }
        BasicText(report.moneyNote, style = reportFootnote)
        for (note in report.notes) BasicText(note, style = reportFootnote)
    }
    for (chart in report.charts) Chart(chart, report.day, ::choose)
    BasicText(report.chartsNote, style = reportFootnote)
    BusSection(report.pressureTitle) {
        if (report.noPressure.isNotEmpty()) BasicText(report.noPressure, style = reportBody)
        for (stop in report.pressure) {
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
private fun Chart(chart: BusChart, chosen: UInt, choose: (UInt) -> Unit) {
    BusSection(chart.title) {
        BasicText(chart.value, style = heading.copy(fontSize = 22.sp))
        BasicText(chart.caption, style = reportFootnote)
        // The bars leave no room for larger figures, so theirs stop growing
        // as those of the bars of the screen do.
        BarText {
            Row(Modifier.fillMaxWidth()) {
                for (bar in chart.bars) {
                    val on = bar.day == chosen
                    val words = caption.copy(fontWeight = if (on) FontWeight.Bold else FontWeight.Normal)
                    Column(
                        Modifier.weight(1f).selectable(on, role = Role.Tab) { choose(bar.day) }
                            .clearAndSetSemantics { contentDescription = bar.spoken },
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Column(
                            Modifier.height(76.dp), verticalArrangement = Arrangement.Bottom,
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            BasicText(bar.value, style = words, maxLines = 1)
                            Box(
                                Modifier.size(22.dp, maxOf(2f, 52f * bar.height).dp)
                                    .background(if (on) sun else ink, RoundedCornerShape(topStart = 3.dp, topEnd = 3.dp)))
                        }
                        Box(Modifier.fillMaxWidth().height(1.dp).background(ink.copy(alpha = 0.35f)))
                        BasicText(bar.label, style = words, maxLines = 1)
                    }
                }
            }
        }
    }
}
