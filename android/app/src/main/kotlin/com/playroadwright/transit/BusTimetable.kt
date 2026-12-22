package com.playroadwright.transit

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.caption
import com.playroadwright.game.transit.BusDraft
import com.playroadwright.game.transit.BusPlan
import com.playroadwright.game.transit.BusTool
import com.playroadwright.ink
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportFootnote
import com.playroadwright.sun
import kotlin.math.roundToInt
import uniffi.roadwright_native.BusSchedule

// The demand of each hour beside the buses, and the stop times of the first
// trips each way.
@Composable
internal fun BusTimetable(tool: BusTool, draft: BusDraft, plan: BusPlan, schedule: BusSchedule, clock: Int, names: List<String>) {
    BusSection("Hourly demand") {
        var hour by rememberSaveable { mutableStateOf<Int?>(null) }
        BasicText(hour?.let { schedule.hours[it].reading } ?: schedule.legend, style = reportFootnote)
        // Every label must stand under its bar, so none of this grows past
        // the size of the bars of the screen.
        BarText {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                HourBars(schedule, clock, hour) { hour = it }
                Row(Modifier.fillMaxWidth().clearAndSetSemantics {}, horizontalArrangement = Arrangement.SpaceBetween) {
                    for (label in listOf(0, 6, 12, 18, 24)) BasicText("%02d:00".format(label), style = caption)
                }
                ServiceStrip(draft, schedule, clock)
            }
        }
        if (schedule.noDemand.isNotEmpty()) BasicText(schedule.noDemand, style = reportBody)
        if (draft.periods.isEmpty()) {
            BasicText("Match demand appears once the day has periods.", style = reportFootnote)
        } else {
            BusAction("Match demand", enabled = schedule.noDemand.isEmpty()) {
                tool.schedule(draft.matched(schedule.hours.map { it.demand.toInt() }, plan.seconds))
            }
        }
    }
    var reverse by rememberSaveable { mutableStateOf(false) }
    BusSection("Projected times") {
        BusPicker("Direction", listOf(false, true), reverse, { "To ${if (it) names.first() else names.last()}" }) { reverse = it }
        val trips = remember(draft, plan, reverse) { draft.departures(plan, if (reverse) plan.times.last() else 0.0) }
        if (trips.isEmpty()) {
            BasicText("No departures in this direction.", style = reportBody)
        } else {
            Trips(plan, if (reverse) names.reversed() else names, trips, if (reverse) names.size - 1 else 0)
        }
        BasicText(
            "From the first period of the day. Traffic and returning buses can change these times.", style = reportFootnote)
    }
}

// A bar for each hour, yellow in the period of the town clock. Touch or
// slide to read an hour. A screen reader changes the hour as on a slider.
@Composable
private fun HourBars(schedule: BusSchedule, clock: Int, chosen: Int?, choose: (Int) -> Unit) {
    val most = maxOf(1u, schedule.hours.maxOf { it.demand }).toFloat()
    fun PointerInputScope.pick(x: Float) = choose((x / size.width * 24).toInt().coerceIn(0, 23))
    Row(
        Modifier.fillMaxWidth().height(96.dp)
            .pointerInput(Unit) { detectTapGestures { pick(it.x) } }
            .pointerInput(Unit) { detectHorizontalDragGestures { change, _ -> pick(change.position.x) } }
            .clearAndSetSemantics {
                contentDescription = "Demand by hour"
                stateDescription = schedule.hours[chosen ?: 0].reading
                progressBarRangeInfo = ProgressBarRangeInfo((chosen ?: 0).toFloat(), 0f..23f, steps = 22)
                setProgress { value ->
                    choose(value.roundToInt().coerceIn(0, 23))
                    true
                }
            },
        verticalAlignment = Alignment.Bottom,
    ) {
        for ((hour, bar) in schedule.hours.withIndex()) {
            Box(
                Modifier.weight(1f).fillMaxHeight().padding(horizontal = 1.dp)
                    .background(if (hour == chosen) ink.copy(alpha = 0.12f) else Color.Transparent, RoundedCornerShape(3.dp)),
                contentAlignment = Alignment.BottomCenter,
            ) {
                Box(
                    Modifier.fillMaxWidth().fillMaxHeight(maxOf(0.02f, bar.demand.toFloat() / most))
                        .background(if (bar.period == schedule.hours[clock].period) sun else ink, RoundedCornerShape(2.dp)))
            }
        }
    }
}

// The buses of each period, under the hours it runs.
@Composable
private fun ServiceStrip(draft: BusDraft, schedule: BusSchedule, clock: Int) {
    val starts = (listOf(0) + draft.hours.map { it[0] }).distinct().sorted()
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        for ((i, start) in starts.withIndex()) {
            val hours = (starts.getOrNull(i + 1) ?: 24) - start
            val period = schedule.hours[start].period
            // A moment ago the draft had other periods.
            val count = draft.hours.getOrNull(period.toInt())?.get(1) ?: 0
            BasicText(
                if (count == 0) "Off" else if (hours < 4) "$count" else busCount(count),
                Modifier.weight(hours.toFloat())
                    .background(
                        if (period == schedule.hours[clock].period) sun else ink.copy(alpha = 0.08f), RoundedCornerShape(5.dp))
                    .padding(vertical = 4.dp),
                style = caption.copy(textAlign = TextAlign.Center), maxLines = 1,
                autoSize = TextAutoSize.StepBased(minFontSize = 7.sp, maxFontSize = 12.sp))
        }
    }
}

// The time at each stop, a column for each trip. The stops stay while the
// trips scroll sideways. A screen reader reads one trip at a time.
@Composable
private fun Trips(plan: BusPlan, stops: List<String>, trips: List<Double>, offset: Int) {
    val times = remember(plan, stops, offset) {
        stops.indices.map { i -> plan.legs.drop(offset).take(i).sum() * 6 }
    }
    fun clock(minutes: Double) = minutes.roundToInt().mod(1440).let { "%02d:%02d".format(it / 60, it % 60) }
    BarText {
        Row(Modifier.fillMaxWidth()) {
            Column(Modifier.weight(0.42f).clearAndSetSemantics {}) {
                Cell { BasicText("Stop", style = caption.copy(fontWeight = FontWeight.Bold)) }
                for (stop in stops) Cell {
                    BasicText(stop, style = caption, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
            }
            LazyRow(Modifier.weight(0.58f)) {
                items(trips.size) { trip ->
                    Column(
                        Modifier.width(62.dp).clearAndSetSemantics {
                            contentDescription = "Trip ${trip + 1}: " +
                                stops.indices.joinToString { "${stops[it]} ${clock(trips[trip] + times[it])}" }
                        },
                        horizontalAlignment = Alignment.End,
                    ) {
                        Cell { BasicText("Trip ${trip + 1}", style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 1) }
                        for (time in times) Cell { BasicText(clock(trips[trip] + time), style = caption) }
                    }
                }
            }
        }
    }
}

// Every cell is as tall as two lines of a long stop name.
@Composable
private fun Cell(content: @Composable () -> Unit) =
    Box(Modifier.height(44.dp), contentAlignment = Alignment.CenterStart) { content() }
