package com.playroadwright.progression

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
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
import com.playroadwright.game.progression.summary
import com.playroadwright.heading
import com.playroadwright.land.LandExpansion
import com.playroadwright.letters.LettersLink
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.windowHeight
import com.playroadwright.statistics.StatisticsLink
import kotlinx.coroutines.launch
import uniffi.roadwright_native.GuideStep
import uniffi.roadwright_native.LevelReward
import uniffi.roadwright_native.NewUnlock
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.QueueAdvice
import uniffi.roadwright_native.RoadReport
import uniffi.roadwright_native.TownProgress

// Open the town overview. The play menu's "Town overview" opens it, and
// the commute banner opens it with the traffic results first. The day
// report opens it with the road report first and open. `leaving` runs when
// a step or a letter it shows leads to the map.
fun showOverview(
    progress: Progress, sheets: Sheets, trafficFirst: Boolean = false, roadsFirst: Boolean = false,
    leaving: () -> Unit = {},
) {
    // An overview that is open already goes back to its top.
    val scroll = ScrollState(0)
    sheets.show(overviewTitle(progress, goalsOnly = false)) {
        TownOverview(
            progress, sheets, trafficFirst = trafficFirst, roadsFirst = roadsFirst, scroll = scroll, leaving = leaving)
    }
}

// Open the goals of the level, from the level button or a reward.
fun showGoals(progress: Progress, sheets: Sheets, leaving: () -> Unit = {}) =
    sheets.show(overviewTitle(progress, goalsOnly = true)) {
        TownOverview(progress, sheets, goalsOnly = true, leaving = leaving)
    }

// What TalkBack calls the overview, or the goals, as it opens: its heading.
private fun overviewTitle(progress: Progress, goalsOnly: Boolean) =
    if (goalsOnly) "City Level ${progress.session.status?.level ?: 1u}" else "Town overview"

// The town at a glance: the next step, the level, the last day, traffic,
// land and the goals. The goals sheet shows only what concerns the
// level. Ported from the iOS TownOverview.
@Composable
private fun TownOverview(
    progress: Progress,
    sheets: Sheets,
    goalsOnly: Boolean = false,
    trafficFirst: Boolean = false,
    roadsFirst: Boolean = false,
    scroll: ScrollState = rememberScrollState(),
    leaving: () -> Unit = {},
) {
    val session = progress.session
    val hints = levelHints()
    val scope = rememberCoroutineScope()
    var town by remember { mutableStateOf<TownProgress?>(null) }
    var queue by remember { mutableStateOf<QueueAdvice?>(null) }
    var roads by remember { mutableStateOf<RoadReport?>(null) }
    var unlocks by remember { mutableStateOf(emptyList<NewUnlock>()) }
    var survey by remember { mutableStateOf<MapPaths?>(null) }
    LaunchedEffect(session.map) {
        val map = session.map
        // Read these once, never on every clock refresh.
        val advice = if (goalsOnly) null else progress.queueAdvice()
        if (session.map === map) queue = advice
        progress.refreshReport {
            val next = progress.townProgress()
            val report = if (goalsOnly) null else progress.roadReport()
            val opens = if (next?.level == town?.level) unlocks else progress.nextUnlocks()
            if (session.map !== map) return@refreshReport
            survey = map
            roads = report
            unlocks = opens
            town = next
        }
    }
    LaunchedEffect(session.error) { if (session.error != null) sheets.close() }
    // Come back here from a page that opened from this one.
    val reopen = {
        sheets.show(overviewTitle(progress, goalsOnly)) {
            TownOverview(progress, sheets, goalsOnly, trafficFirst, roadsFirst, scroll, leaving)
        }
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
    // A phone on its side moves an opened card to the left.
    val compact = windowHeight() < 480.dp
    val take: (GuideStep) -> Unit = { step ->
        survey?.let { map -> scope.launch { takeGoalStep(progress, sheets, step, map, compact, leaving, leave) } }
    }
    val changes = @Composable {
        roads?.let { report ->
            RoadChanges(report, open = roadsFirst) { queue ->
                survey?.let { map -> scope.launch { if (progress.openQueue(queue, map)) leave() } }
            }
        }
    }
    val current = town
    // The level alone, so the sheet does not redraw with every step.
    val level by remember(session) { derivedStateOf { session.status?.level ?: 1u } }
    ReportSheet(
        if (goalsOnly) "City Level $level" else "Town overview", "Done", sheets::close,
        subtitle = current?.clock, scroll = scroll,
    ) {
        if (current == null) {
            Box(Modifier.fillMaxWidth().height(120.dp))
            return@ReportSheet
        }
        if (roadsFirst) changes()
        if (trafficFirst) TrafficResults(current, queue, guide, review, laneDelay)
        current.objective?.let { ObjectiveCard(it, guide) }
        val card = current.card
        if (card != null && card.guide.isNotEmpty()) {
            Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ReportHeader("Next step")
                GuideItems(progress, card.guide, stops = true, leave, take)
            }
        }
        if (!goalsOnly) {
            Summary(progress, current, sheets, reopen, leave)
            Results(current)
            if (!roadsFirst) changes()
            if (!trafficFirst) TrafficResults(current, queue, guide, review, laneDelay)
        }
        LandButton(progress, sheets, missions = current.mission != null, back = reopen)
        val mission = current.mission
        if (mission != null && card != null) {
            MissionCard(card, take)
            Rewards(mission.next, unlocks)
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
        val card = town.card
        ReportHeader(if (card == null) "All tools" else "City Level ${town.level} · ${card.summary}")
        card?.let { BasicText(it.targets, style = reportFootnote) }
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
private fun Rewards(reward: LevelReward, unlocks: List<NewUnlock>) {
    Column(Modifier.sunCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(ProgressGlyphs.STAR, size = 18.dp)
            ReportHeader("Level ${reward.level} · ${reward.theme}")
        }
        BasicText(reward.summary, style = heading)
        if (unlocks.isNotEmpty()) BasicText("Unlocks ${listed(unlocks.map { it.name })}", style = reportBody)
    }
}

// "A", "A and B", "A, B, and C".
private fun listed(items: List<String>): String = when (items.size) {
    1 -> items[0]
    2 -> "${items[0]} and ${items[1]}"
    else -> items.dropLast(1).joinToString(", ") + ", and " + items.last()
}

// How the last day went and what a day pays, in the words of the web.
@Composable
private fun Results(town: TownProgress) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReportHeader("Day results")
        BasicText(town.payRecord, style = reportBody)
        if (town.payRules.isNotEmpty()) BasicText(town.payRules, style = reportFootnote)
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
