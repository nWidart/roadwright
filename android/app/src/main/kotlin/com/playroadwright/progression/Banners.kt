package com.playroadwright.progression

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.playroadwright.buildings.catalogueTab
import com.playroadwright.buildings.showBuildings
import com.playroadwright.caption
import com.playroadwright.game.areas.AreaPlanner
import com.playroadwright.game.progression.CommuteFeedback
import com.playroadwright.game.progression.DailyNotice
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.attendance
import com.playroadwright.game.progression.averages
import com.playroadwright.game.progression.mapHint
import com.playroadwright.game.progression.payment
import com.playroadwright.game.progression.summary
import com.playroadwright.game.progression.words
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.land.showLand
import com.playroadwright.paper
import com.playroadwright.roads.showRoads
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.sun
import kotlin.time.TimeSource
import kotlinx.coroutines.delay
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.LevelReward

// The one banner above the bar, in the order iOS shows them: a level
// reward, then the day report, then the commute comparison. None shows
// over a sheet or under the area planner.
@Composable
fun ProgressBanner(progress: Progress, sheets: Sheets, modifier: Modifier = Modifier) {
    if (sheets.shown != null || progress.session.tool is AreaPlanner) return
    val reward = progress.visibleReward
    val day = progress.visibleDay
    val sample = progress.visibleCommutes
    when {
        reward != null -> RewardBanner(progress, reward, sheets, modifier)
        day != null -> DailyBanner(progress, day, modifier)
        sample != null -> CommuteBanner(
            sample, modifier,
            details = {
                progress.commutes = CommuteFeedback.Dismissed
                showOverview(progress, sheets, trafficFirst = true)
            },
            dismiss = { progress.commutes = CommuteFeedback.Dismissed })
    }
}

// The reward of a level just reached. Level 2 also offers the new roads
// and buildings.
@Composable
private fun RewardBanner(progress: Progress, reward: LevelReward, sheets: Sheets, modifier: Modifier) {
    val session = progress.session
    var next by remember(reward.level) { mutableStateOf<String?>(null) }
    LaunchedEffect(reward.level) {
        val town = progress.townProgress()
        if (town?.level == reward.level) next = town.mission?.challenge?.goal ?: town.mapHint
    }
    fun leave(then: () -> Unit = {}) {
        progress.reward = null
        then()
    }
    val bordered = ink.copy(alpha = 0.1f)
    val title = if (reward.level == 2u) "Level 1 complete · Level 2 unlocked" else "City level ${reward.level}"
    // TalkBack reads a pane's title when it appears. Give one only to a
    // reward it has not read yet, while this banner shows.
    val announce = remember(reward) { !progress.rewardAnnounced }
    LaunchedEffect(reward) { progress.announced(reward) }
    Column(
        modifier.widthIn(max = 340.dp).background(sun, RoundedCornerShape(18.dp))
            .semantics { if (announce) paneTitle = "$title. ${reward.summary}" }
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(ProgressGlyphs.STAR, size = 16.dp)
            BasicText(title, style = heading)
        }
        BasicText(reward.summary, style = caption.copy(fontWeight = FontWeight.Bold))
        if (reward.unlocks.isNotEmpty()) Unlocks(reward.unlocks)
        next?.let { BasicText("Next · $it", style = caption.copy(fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)) }
        Row(Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (reward.tileTokens > 0u && session.map?.snapshot?.unlockable?.isNotEmpty() == true) {
                ReportButton("Expand map", fill = bordered) { leave { showLand(progress, sheets) } }
            }
            ReportButton("Level ${reward.level} goals", fill = bordered) { leave { showGoals(progress, sheets) } }
            if (reward.level != 2u) ReportButton("Done", fill = bordered) { leave() }
        }
        if (reward.level == 2u) {
            Row(Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (reward.unlocks.isNotEmpty()) {
                    ReportButton("Roads", fill = bordered) { leave { showRoads(session, sheets) } }
                }
                // The new cards are homes first, as on iOS.
                if (reward.buildings > 0u) {
                    ReportButton("Buildings", fill = bordered) {
                        leave {
                            catalogueTab = 0
                            showBuildings(session, sheets)
                        }
                    }
                }
                ReportButton("Done", fill = bordered) { leave() }
            }
        }
    }
}

// The roads a level opens, or how many when the names do not fit on a line.
@Composable
private fun Unlocks(roads: List<String>) {
    val style = caption.copy(textAlign = TextAlign.Center)
    val measurer = rememberTextMeasurer()
    BoxWithConstraints {
        val all = roads.joinToString(" · ")
        val fits = measurer.measure(all, style, maxLines = 1).size.width <= constraints.maxWidth
        BasicText(if (fits) all else "${roads.size} new roads", style = style)
    }
}

// The report at midnight. It stays for 15 seconds of play. A tap on it
// closes it.
@Composable
private fun DailyBanner(progress: Progress, notice: DailyNotice, modifier: Modifier) {
    val session = progress.session
    val day = notice.result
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
    val worst = notice.worst?.takeIf { notice.revision == session.map?.snapshot?.revision }
    val heading = "Day ${day.day} · ${day.attendance}"
    // Read once when the report first appears, as on iOS.
    val announce = remember(notice.id) { !notice.announced }
    LaunchedEffect(notice.id) { progress.announced(notice) }
    ReportBanner(modifier, close = { progress.daily = null }, closeLabel = "Dismiss day results") {
        Column(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                .clickable(onClickLabel = "Dismiss day results", role = Role.Button) { progress.daily = null }
                .semantics { if (announce) paneTitle = "$heading. ${day.payment}" },
            verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
        ) {
            BasicText(heading, style = caption.copy(fontWeight = FontWeight.Bold))
            BasicText(day.payment, style = caption)
            if (notice.extra.isNotEmpty()) BasicText(notice.extra, style = caption)
        }
        worst?.let {
            Row(
                Modifier.defaultMinSize(minHeight = 44.dp)
                    .clickable(onClickLabel = "Show on the map", role = Role.Button) { progress.locateWorst(notice) },
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GlyphImage(ProgressGlyphs.SCOPE, size = 14.dp)
                BasicText("Worst junction · ${it.words}", style = caption.copy(fontWeight = FontWeight.Bold))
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
