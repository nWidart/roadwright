package com.playroadwright.progression

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.game.areas.AreaPlanner
import com.playroadwright.game.progression.CommuteFeedback
import com.playroadwright.game.progression.DailyNotice
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.averages
import com.playroadwright.heading
import com.playroadwright.paper
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import kotlin.time.TimeSource
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.DayLink

// The window of a new level, or the one banner above the bar: the day
// report, then the commute comparison. None shows over a sheet or under
// the area planner. `leaving` is as in `showOverview`.
@Composable
fun ProgressBanner(progress: Progress, sheets: Sheets, modifier: Modifier = Modifier, leaving: () -> Unit) {
    val scope = rememberCoroutineScope()
    if (sheets.shown != null || progress.session.tool is AreaPlanner) return
    val levelUp = progress.visibleLevelUp
    val day = progress.visibleDay
    val sample = progress.visibleCommutes
    when {
        levelUp != null -> key(levelUp) { LevelUpDialog(progress, levelUp, sheets, leaving) }
        day != null -> DailyBanner(progress, day, sheets, modifier, leaving)
        sample != null -> CommuteBanner(
            sample, modifier,
            details = {
                progress.commutes = CommuteFeedback.Dismissed
                scope.launch {
                    // A made-up town compares commutes in its road report.
                    val roads = progress.roadReport()?.repair != null
                    showOverview(progress, sheets, trafficFirst = !roads, roadsFirst = roads, leaving = leaving)
                }
            },
            dismiss = { progress.commutes = CommuteFeedback.Dismissed })
    }
}

// The report at midnight, as the web's day card. It stays for 15 seconds of
// play. A tap on it closes it.
@Composable
private fun DailyBanner(
    progress: Progress, notice: DailyNotice, sheets: Sheets, modifier: Modifier, leaving: () -> Unit,
) {
    val session = progress.session
    val day = notice.report
    // Count the time on screen while the town plays, also when it stops early.
    LaunchedEffect(notice.id, session.playing) {
        if (!session.playing) return@LaunchedEffect
        val start = TimeSource.Monotonic.markNow()
        try {
            delay(progress.daily?.remaining ?: return@LaunchedEffect)
        } finally {
            progress.passDay(start.elapsedNow(), notice.id)
        }
    }
    // Read once when the report first appears, as on iOS.
    val announce = remember(notice.id) { !notice.announced }
    LaunchedEffect(notice.id) { progress.announced(notice) }
    ReportBanner(modifier, close = { progress.daily = null }, closeLabel = "Dismiss day results") {
        Column(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                .clickable(onClickLabel = "Dismiss day results", role = Role.Button) { progress.daily = null }
                .semantics { if (announce) paneTitle = "${day.title}. ${day.attendance} ${day.paid}" },
            verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
        ) {
            BasicText(day.title, style = heading)
            BasicText(day.attendance, style = caption)
            BasicText(day.paid, style = caption)
        }
        day.note?.takeIf { progress.leads(notice) }?.let { note ->
            val roads = note.link == DayLink.RoadReport
            Row(
                Modifier.defaultMinSize(minHeight = 44.dp)
                    .clickable(onClickLabel = if (roads) "Show road report" else "Show on the map", role = Role.Button) {
                        if (roads) {
                            progress.daily = null
                            showOverview(progress, sheets, roadsFirst = true, leaving = leaving)
                        } else {
                            progress.locateWorst(notice)
                        }
                    },
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BasicText(note.text, Modifier.weight(1f), style = caption.copy(fontWeight = FontWeight.Bold))
                GlyphImage(if (roads) ProgressGlyphs.FORWARD else ProgressGlyphs.SCOPE, size = 14.dp)
            }
        }
    }
}

// Commute times before and after a road edit, once three commuters
// repeated their trip.
@Composable
private fun CommuteBanner(sample: CommuteSample, modifier: Modifier, details: () -> Unit, dismiss: () -> Unit) {
    ReportBanner(modifier, close = dismiss, closeLabel = "Dismiss commute comparison") {
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                .clickable(onClickLabel = "Show commute details in Town overview", role = Role.Button, onClick = details),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                BasicText(
                    "Road edit · ${sample.count} repeat commuters", style = caption.copy(fontWeight = FontWeight.Bold))
                BasicText(sample.averages, style = caption)
            }
            GlyphImage(ProgressGlyphs.FORWARD, Modifier.padding(start = 4.dp), size = 12.dp)
        }
    }
}

// A report on paper with a cross to close it.
@Composable
private fun ReportBanner(
    modifier: Modifier,
    close: () -> Unit,
    closeLabel: String,
    content: @Composable () -> Unit,
) {
    Row(
        modifier.widthIn(max = 340.dp).background(paper, RoundedCornerShape(18.dp))
            .padding(start = 14.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f, fill = false)) { content() }
        Box(
            Modifier.size(44.dp).clickable(role = Role.Button, onClick = close)
                .semantics { contentDescription = closeLabel },
            contentAlignment = Alignment.Center,
        ) {
            GlyphImage(Glyph.CLOSE, size = 14.dp)
        }
    }
}
