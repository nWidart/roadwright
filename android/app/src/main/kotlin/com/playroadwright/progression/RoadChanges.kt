package com.playroadwright.progression

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.playroadwright.heading
import uniffi.roadwright_native.QueuePeak
import uniffi.roadwright_native.RoadReport

// What the last road edit did to the trips. A made-up town also says who it
// helped, and where the queues of the rush stood. `title` and `change` go on
// the name of the card and on its comparison.
@Composable
internal fun RoadChanges(
    comparison: String,
    report: RoadReport?,
    open: Boolean,
    fold: (Boolean) -> Unit,
    modifier: Modifier,
    title: Modifier,
    change: Modifier,
    show: (QueuePeak) -> Unit,
) {
    Column(modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (report == null) ReportHeader(ROAD_REPORT, title)
        if (comparison.isNotEmpty()) BasicText(comparison, change, style = heading)
        if (report == null) return@Column
        ReportDisclosure({ BasicText(ROAD_REPORT, this, style = reportHeadline) }, open, fold, title) {
            for (line in listOf(report.counts, report.users)) {
                if (line.isNotEmpty()) BasicText(line, style = reportBody)
            }
            for (queue in report.queues) Pill(queue.label, primary = false, Modifier.fillMaxWidth()) { show(queue) }
            if (report.loads.isNotEmpty()) BasicText(report.loads, style = reportBody)
        }
    }
}

private const val ROAD_REPORT = "Road report"
