package com.playroadwright.transit

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.transit.BusDay
import com.playroadwright.game.transit.BusDraft
import com.playroadwright.game.transit.BusPlan
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.busDuration
import com.playroadwright.ink
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportFootnote
import com.playroadwright.sun
import kotlin.math.roundToInt

// Demand by hour and the projected timetable each way. Ported from the
// iOS BusTimetable.
@Composable
internal fun BusTimetable(tool: BusTool, draft: BusDraft, plan: BusPlan, history: List<BusDay>, names: List<String>) {
    val riders = (0 until 24).map { hour -> history.sumOf { it.hourly[hour][0] + it.hourly[hour][1] } }
    val measured = riders.any { it > 0 }
    val demand = if (measured) riders else plan.shifts
    BusSection("Demand by hour") {
        BusBars(demand, null, 100.dp, "Workers by hour")
        BasicText(
            if (measured) "Boardings and missed trips over ${history.size} days" else "Estimated shift starts and ends in reach",
            style = reportFootnote)
        if (draft.periods.isNotEmpty()) {
            BusAction("Match demand", enabled = (demand.maxOrNull() ?: 0) > 0) {
                tool.schedule(draft.matched(demand, plan.seconds))
            }
        }
    }
    var reverse by rememberSaveable { mutableStateOf(false) }
    var index by rememberSaveable { mutableIntStateOf(0) }
    BusSection("Projected timetable") {
        BusPicker("Direction", listOf(false, true), reverse, { if (it) "Return" else "Outbound" }) { reverse = it }
        val trips = draft.departures(plan, if (reverse) plan.times.lastOrNull() ?: 0.0 else 0.0)
        if (trips.isEmpty()) {
            BasicText("No departures", style = reportBody)
        } else {
            val current = minOf(index, trips.size - 1)
            BusStepper("Trip ${current + 1} of ${trips.size}", current, trips.indices, "${current + 1}") { index = it }
            val offset = if (reverse) names.size - 1 else 0
            for (i in names.indices) {
                val seconds = plan.legs.drop(offset).take(i).sum()
                val minute = (trips[current] + seconds * 6).roundToInt().mod(1440)
                ReportRow(names[if (reverse) names.size - i - 1 else i], "%02d:%02d".format(minute / 60, minute % 60))
            }
        }
    }
}

// How the line did, day by day. Ported from the iOS BusPerformance.
@Composable
internal fun BusPerformance(history: List<BusDay>) {
    var day by rememberSaveable { mutableStateOf<Int?>(null) }
    val report = history.firstOrNull { it.day == day } ?: history.lastOrNull() ?: return
    BusSection("Performance") {
        BusBars(history.map { it.completed }, history.indexOf(report), 110.dp, "Completed trips by day") {
            day = history[it].day
        }
        val note = when {
            report.day == history.last().day -> " so far"
            report.partial -> " partial"
            else -> ""
        }
        ReportRow("Day", "${report.day}$note")
        ReportRow("Completed trips", "${report.completed}")
        ReportRow("Boardings", "${report.boarded}")
        ReportRow("Transfers", "${report.connections}")
        ReportRow("Missed connections", "${report.missedConnections}")
        ReportRow("Left behind", "${report.left}")
        ReportRow("Average wait", report.avgWait?.let(::busDuration) ?: "—")
        ReportRow("Full departures", "${report.full} / ${report.departures}")
        ReportRow("Gave up waiting", "${report.missed}")
        report.cars?.let { ReportRow("Est. car trips avoided", "$it") }
        val fares = report.fares
        val funding = report.funding
        val costs = report.costs
        if (fares != null && funding != null && costs != null) {
            if (report.partialFinances) BasicText("Partial financial records", style = caption)
            ReportRow("Fares", dollars(fares))
            ReportRow("Funding", dollars(funding))
            ReportRow("Running costs", dollars(-costs))
            ReportRow("Operating result", dollars(fares + funding - costs), style = reportBody.copy(fontWeight = FontWeight.Bold))
        }
    }
}

// Bars from zero up, the chosen one in yellow. A tap on a bar chooses it
// when `choose` is given.
@Composable
private fun BusBars(values: List<Int>, chosen: Int?, height: Dp, label: String, choose: ((Int) -> Unit)? = null) {
    val high = maxOf(1, values.maxOrNull() ?: 0)
    val tap = if (choose == null || values.isEmpty()) Modifier else Modifier.pointerInput(values.size) {
        detectTapGestures { choose((it.x / size.width * values.size).toInt().coerceIn(values.indices)) }
    }
    Canvas(Modifier.fillMaxWidth().height(height).then(tap).semantics { contentDescription = label }) {
        if (values.isEmpty()) return@Canvas
        val slot = size.width / values.size
        val bar = slot * 0.7f
        drawRect(ink.copy(alpha = 0.35f), Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx()))
        for ((i, value) in values.withIndex()) {
            val length = (size.height - 2.dp.toPx()) * value / high
            drawRoundRect(
                if (i == chosen) sun else ink, Offset(i * slot + (slot - bar) / 2, size.height - 1.dp.toPx() - length),
                Size(bar, length), CornerRadius(2.dp.toPx()))
        }
    }
}
