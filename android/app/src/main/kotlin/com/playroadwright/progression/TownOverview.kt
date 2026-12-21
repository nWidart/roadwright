package com.playroadwright.progression

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.playroadwright.accounts.TownAccounts
import com.playroadwright.game.MapPaths
import com.playroadwright.game.accounts.overviewBudget
import com.playroadwright.game.accounts.percent
import com.playroadwright.game.accounts.wholeNumber
import com.playroadwright.game.junctions.reviewJunction
import com.playroadwright.game.land.landSummary
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.attendance
import com.playroadwright.game.progression.payment
import com.playroadwright.game.progression.step
import com.playroadwright.game.progression.summary
import com.playroadwright.game.progression.trafficBlocked
import com.playroadwright.heading
import com.playroadwright.land.LandExpansion
import com.playroadwright.letters.LettersLink
import com.playroadwright.overlays.ShowCongestionButton
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.windowHeight
import com.playroadwright.statistics.StatisticsLink
import kotlinx.coroutines.launch
import uniffi.roadwright_native.DayResult
import uniffi.roadwright_native.LevelReward
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.QueueAdvice
import uniffi.roadwright_native.TownProgress

// Open the town overview. The play menu's "Town overview" opens it, and
// the commute banner opens it with the traffic results first. `leaving`
// runs when a step or a letter it shows leads to the map.
fun showOverview(progress: Progress, sheets: Sheets, trafficFirst: Boolean = false, leaving: () -> Unit = {}) =
    sheets.show(overviewTitle(progress, goalsOnly = false)) {
        TownOverview(progress, sheets, trafficFirst = trafficFirst, leaving = leaving)
    }

// Open the goals of the level, from the level button or a reward.
fun showGoals(progress: Progress, sheets: Sheets) =
    sheets.show(overviewTitle(progress, goalsOnly = true)) { TownOverview(progress, sheets, goalsOnly = true) }

// What TalkBack calls the overview, or the goals, as it opens: its heading.
private fun overviewTitle(progress: Progress, goalsOnly: Boolean) =
    if (goalsOnly) "Level ${progress.session.status?.level ?: 1u}" else "Town overview"

// The town at a glance: the next step, the level, the last day, traffic,
// land and the goals. The goals sheet shows only what concerns the
// level. Ported from the iOS TownOverview.
@Composable
private fun TownOverview(
    progress: Progress,
    sheets: Sheets,
    goalsOnly: Boolean = false,
    trafficFirst: Boolean = false,
    leaving: () -> Unit = {},
) {
    val session = progress.session
    val hints = levelHints()
    val scope = rememberCoroutineScope()
    var town by remember { mutableStateOf<TownProgress?>(null) }
    var queue by remember { mutableStateOf<QueueAdvice?>(null) }
    var survey by remember { mutableStateOf<MapPaths?>(null) }
    LaunchedEffect(session.map) {
        val map = session.map
        // Sample once when a blocker appears, never on every clock refresh.
        var sampled = false
        progress.refreshReport {
            val next = progress.townProgress()
            if (session.map !== map) return@refreshReport
            val needed = !goalsOnly || next?.trafficBlocked == true
            if (needed != sampled) {
                val advice = if (needed) progress.queueAdvice() else null
                if (session.map !== map) return@refreshReport
                queue = advice
                sampled = needed
            }
            survey = map
            town = next
        }
    }
    LaunchedEffect(session.error) { if (session.error != null) sheets.close() }
    // Come back here from a page that opened from this one.
    val reopen = {
        sheets.show(overviewTitle(progress, goalsOnly)) { TownOverview(progress, sheets, goalsOnly, trafficFirst, leaving) }
    }
    // Go to the map, to a step or a letter.
    val leave = {
        leaving()
        sheets.close()
    }
    val guide = { step: NextStep ->
        if (survey?.let { progress.guide(step, it) } == true) leave() else sheets.close()
    }
    // Centre the queue and open its junction.
    val review: (QueueAdvice) -> Unit = { report ->
        survey?.let { map -> scope.launch { if (progress.reviewJunction(report, map)) leave() } }
    }
    // Centre the queue and show the traffic flow there.
    val laneDelay = { report: QueueAdvice -> if (survey?.let { progress.showLaneDelay(report, it) } == true) leave() }
    val current = town
    // The level alone, so the sheet does not redraw with every step.
    val level by remember(session) { derivedStateOf { session.status?.level ?: 1u } }
    ReportSheet(
        if (goalsOnly) "Level $level" else "Town overview", "Done", sheets::close,
        subtitle = current?.clock,
    ) {
        if (current == null) {
            Box(Modifier.fillMaxWidth().height(120.dp))
            return@ReportSheet
        }
        if (trafficFirst) TrafficResults(current, queue, guide, review, laneDelay)
        current.objective?.let { ObjectiveCard(it, guide) }
        if (!goalsOnly) {
            Summary(progress, current, sheets, reopen, leave)
            Results(current.lastDay)
        }
        if (!trafficFirst && (!goalsOnly || current.trafficBlocked)) TrafficResults(current, queue, guide, review, laneDelay)
        if (current.trafficBlocked && queue == null) ShowCongestionButton(progress, survey, leave)
        LandButton(progress, sheets, missions = current.mission != null, back = reopen)
        val mission = current.mission
        if (mission != null) {
            val crossing = current.level == 1u && current.scenario == "river" && mission.challenge?.done == false
            // A phone on its side moves an opened card to the left.
            val compact = windowHeight() < 480.dp
            MissionCard(crossing, mission, current::step) { goal ->
                val map = survey ?: return@MissionCard
                scope.launch {
                    if (progress.guide(goal, current.level, map, compact)) leave()
                }
            }
            Rewards(mission.next)
            ReportToggle("Show map hints", hints.shown, hints::show)
        } else {
            BasicText("Missions are off with unlimited buildings.", style = reportBody)
        }
    }
}

@Composable
private fun Summary(progress: Progress, town: TownProgress, sheets: Sheets, back: () -> Unit, leave: () -> Unit) {
    val session = progress.session
    Column(Modifier.sunCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReportHeader("City level ${town.level}")
        if (town.scenario.isNotEmpty()) {
            val completed = town.level > 1u && town.mission != null
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                GlyphImage(if (completed) ProgressGlyphs.DONE else ProgressGlyphs.FLAG, size = 18.dp)
                BasicText(scenarioName(town.scenario) + if (completed) " · Complete" else "", style = heading)
            }
        }
        Divider()
        ReportRow("Population", wholeNumber(town.people.toLong()))
        ReportRow("Happiness", town.happiness?.let { percent(it, digits = 0) } ?: "No residents")
        ReportRow("Budget", if (town.freeBuild) "Free build" else overviewBudget(town.budget))
        LettersLink(progress.inspection, leave)
        if (session.sandbox) {
            BasicText(
                "Sandbox · Free roads and buses. No earnings or saves. Choose Exit sandbox to return.",
                style = reportBody)
        } else {
            // The switch follows the town as it plays, not only this reading.
            val free by remember(session) { derivedStateOf { session.status?.freeBuild } }
            ReportToggle("Free build for this town", free ?: town.freeBuild, progress::setFreeBuild)
            BasicText(
                "Free build removes road and bus costs and stops daily earnings. It saves with this town and " +
                    "leaves tool unlocks and missions unchanged.",
                style = reportFootnote)
            if (!town.freeBuild) {
                ReportLink("Town accounts", ProgressGlyphs.LEDGER) { sheets.show("Town accounts") { TownAccounts(progress, back) } }
            }
        }
        StatisticsLink(progress, sheets, back, leave)
    }
}

private fun scenarioName(name: String): String = when (name) {
    "river" -> "River crossing"
    "freight" -> "Freight district"
    "peak" -> "Morning peak"
    else -> name.replaceFirstChar { it.uppercase() }
}

@Composable
private fun Rewards(reward: LevelReward) {
    Column(Modifier.sunCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(ProgressGlyphs.STAR, size = 18.dp)
            ReportHeader("Level ${reward.level} · ${reward.theme}")
        }
        BasicText(reward.summary, style = heading)
        if (reward.unlocks.isNotEmpty()) BasicText("Unlocks ${listed(reward.unlocks)}", style = reportBody)
    }
}

// "A", "A and B", "A, B, and C".
private fun listed(items: List<String>): String = when (items.size) {
    1 -> items[0]
    2 -> "${items[0]} and ${items[1]}"
    else -> items.dropLast(1).joinToString(", ") + ", and " + items.last()
}

@Composable
private fun Results(day: DayResult?) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (day != null) {
            ReportHeader("Day ${day.day} results")
            BasicText(day.attendance, style = reportBody)
            BasicText(day.payment, style = heading)
        } else {
            ReportHeader("Day results")
            BasicText("The first results arrive at midnight.", style = reportBody)
        }
    }
}

// The way to the map tiles, in a town that has land to unlock.
@Composable
private fun LandButton(progress: Progress, sheets: Sheets, missions: Boolean, back: () -> Unit) {
    val map = progress.session.map ?: return
    if (!map.locked) return
    ReportLink("Map tiles", ProgressGlyphs.TILES, Modifier.reportCard(), map.landSummary) {
        sheets.show("Map tiles") { LandExpansion(progress, missions, back) }
    }
}

// A row that opens another page of the sheet, or shows something on the
// map, with what is there on the right. `hint` says what a tap does.
@Composable
internal fun ReportLink(
    title: String,
    glyph: Glyph,
    modifier: Modifier = Modifier,
    value: String? = null,
    hint: String? = null,
    open: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
            .clickable(onClickLabel = hint, role = Role.Button, onClick = open)
            .then(modifier),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(glyph, size = 18.dp)
        BasicText(title, Modifier.weight(1f), style = heading)
        value?.let { BasicText(it, style = reportBody, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        GlyphImage(ProgressGlyphs.FORWARD, Modifier.padding(end = 2.dp), size = 12.dp)
    }
}
