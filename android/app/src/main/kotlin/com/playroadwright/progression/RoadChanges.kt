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

// What the last road edit did to the commutes, and the queues before and
// after it. Only made-up towns keep this report. `open` shows it open at
// once, for the link of a day report.
@Composable
internal fun RoadChanges(report: RoadReport, open: Boolean, show: (QueuePeak) -> Unit) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (report.change.isNotEmpty()) BasicText(report.change, style = heading)
        ReportDisclosure({ BasicText("Road changes and queues", this, style = reportHeadline) }, open) {
            for (line in listOf(report.counts, report.users)) {
                if (line.isNotEmpty()) BasicText(line, style = reportBody)
            }
            for (queue in report.queues) Pill(queue.label, primary = false, Modifier.fillMaxWidth()) { show(queue) }
            BasicText(report.loads, style = reportBody)
        }
    }
}
