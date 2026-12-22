package com.playroadwright.progression

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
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
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.playroadwright.accounts.CityFinances
import com.playroadwright.caption
import com.playroadwright.game.MapPaths
import com.playroadwright.game.junctions.reviewJunction
import com.playroadwright.game.land.landSummary
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.QueueReview
import com.playroadwright.game.progression.summary
import com.playroadwright.heading
import com.playroadwright.land.showLand
import com.playroadwright.largeFont
import com.playroadwright.letters.LettersLink
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.windowHeight
import com.playroadwright.statistics.StatisticsLink
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import uniffi.roadwright_native.GuideStep
import uniffi.roadwright_native.LevelReward
import uniffi.roadwright_native.NewUnlock
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.RoadReport
import uniffi.roadwright_native.TownGlance
import uniffi.roadwright_native.TownProgress

// Where a button leads in the overview: the queue at the top, or the road
// report, by its comparison of trips or by its name. TalkBack goes there too.
enum class OverviewTop { QUEUE, COMPARISON, ROADS }

// The town as the overview last read it, and the map of that moment.
private class OverviewReading(
    val map: MapPaths?,
    val town: TownProgress,
    val glance: TownGlance?,
    val roads: RoadReport?,
    val unlocks: List<NewUnlock>,
)

// What an open overview keeps while a page opens from it, a home grows or
// the phone turns.
private class OverviewState(
    val goalsOnly: Boolean, val top: OverviewTop? = null, val queue: QueueReview = QueueReview(),
) {
    // The page draws this at once when it comes back. An empty page would
    // lose the place of `scroll`.
    var reading by mutableStateOf<OverviewReading?>(null)
    val scroll = ScrollState(0)
    var roadsOpen by mutableStateOf(top == OverviewTop.ROADS || top == OverviewTop.COMPARISON)
    // How far down the road report is, once it shows.
    var roadsAt by mutableStateOf<Int?>(null)
    // Lead there once, and leave the player alone after that.
    var led = top == null
    // For TalkBack, on the words that `top` names.
    val heard = FocusRequester()
}

// Open the town overview, from the play menu, the banners or Review traffic.
// One that is open already starts again at its top.
fun showOverview(progress: Progress, sheets: Sheets, top: OverviewTop? = null) =
    show(progress, sheets, OverviewState(goalsOnly = false, top))

// Open it at a queue that was just read.
internal fun showOverview(progress: Progress, sheets: Sheets, queue: QueueReview) =
    show(progress, sheets, OverviewState(goalsOnly = false, OverviewTop.QUEUE, queue))

// Open the goals of the level, from the level button or its window.
fun showGoals(progress: Progress, sheets: Sheets) = show(progress, sheets, OverviewState(goalsOnly = true))

// TalkBack calls the overview, or the goals, by its heading.
private fun show(progress: Progress, sheets: Sheets, state: OverviewState) =
    sheets.show(if (state.goalsOnly) "City Level ${progress.session.status?.level ?: 1u}" else "Town overview") {
        TownOverview(progress, sheets, state)
    }

// How the town is doing and what needs a look: the longest queue, four
// numbers, the last day, and the ways to the rest. The goals sheet shows only
// what concerns the level. Ported from the iOS TownOverview.
@Composable
private fun TownOverview(progress: Progress, sheets: Sheets, state: OverviewState) {
    val session = progress.session
    val goalsOnly = state.goalsOnly
    val hints = levelHints()
    val scope = rememberCoroutineScope()
    LaunchedEffect(session.map, state) {
        val map = session.map
        if (!goalsOnly) progress.review(state.queue)
        progress.refreshReport {
            val last = state.reading
            val next = if (goalsOnly) null else progress.overview()
            val town = (if (goalsOnly) progress.townProgress() else next?.town) ?: return@refreshReport
            val unlocks = if (town.level == last?.town?.level) last.unlocks else progress.nextUnlocks()
            if (session.map === map) state.reading = OverviewReading(map, town, next?.glance, next?.roads, unlocks)
        }
    }
    val survey = state.reading?.map
    val glance = state.reading?.glance
    val roads = state.reading?.roads
    LaunchedEffect(session.error) { if (session.error != null) sheets.close() }
    // Come back here from a page that opened from this one.
    val reopen = { show(progress, sheets, state) }
    // Go to the map, to a step or a letter.
    val leave = sheets::leave
    val guide = { step: NextStep ->
        if (survey?.let { progress.guide(step, it) } == true) leave() else sheets.close()
    }
    // A phone on its side moves an opened card to the left.
    val compact = windowHeight() < 480.dp
    val take: (GuideStep) -> Unit = { step ->
        survey?.let { map -> scope.launch { takeGoalStep(progress, sheets, step, map, compact, leave) } }
    }
    val current = state.reading?.town
    val queue = progress.current(state.queue)
    val comparison = current?.comparison.orEmpty()
    val changed = !goalsOnly && (roads != null || comparison.isNotEmpty())
    LaunchedEffect(state, current != null) {
        if (state.led || current == null) return@LaunchedEffect
        state.led = true
        if (state.top != OverviewTop.QUEUE) {
            if (!changed) return@LaunchedEffect
            state.scroll.scrollTo(snapshotFlow { state.roadsAt }.filterNotNull().first())
        }
        // TalkBack goes to the top of a new sheet first.
        delay(700)
        state.heard.requestFocus()
    }
    // The words that a button led to.
    fun Modifier.heard(top: OverviewTop) = if (state.top == top) focusRequester(state.heard).focusable() else this
    // The level alone, so the sheet does not redraw with every step.
    val level by remember(session) { derivedStateOf { session.status?.level ?: 1u } }
    val now = listOfNotNull(current?.clock, glance?.people).joinToString(" · ")
    // Let large text scroll away with the rest.
    val large = largeFont()
    ReportSheet(
        if (goalsOnly) "City Level $level" else "Town overview", "Done", sheets::close,
        subtitle = now.takeUnless { large || it.isEmpty() }, scroll = state.scroll,
    ) {
        if (current == null) {
            Box(Modifier.fillMaxWidth().height(120.dp))
            return@ReportSheet
        }
        if (large) BasicText(now, style = caption)
        queue?.let {
            QueueCard(
                it, Modifier.heard(OverviewTop.QUEUE),
                // Centre the queue and open its junction.
                lanes = { report -> survey?.let { map -> scope.launch { if (progress.reviewJunction(report, map)) leave() } } },
                // Centre the queue and show the traffic flow there.
                laneDelay = { report -> if (survey?.let { map -> progress.showLaneDelay(report, map) } == true) leave() })
        }
        glance?.let { numbers ->
            TownNumbers(numbers.vitals, progress.layers.shownLayer) { if (progress.show(it)) leave() }
            numbers.growth?.let { GrowthCard(it) }
            numbers.lastDay?.let { LastDayCard(it) }
        }
        if (!goalsOnly) {
            Places(progress, current, sheets, reopen, leave)
            if (changed) {
                RoadChanges(
                    comparison, roads, state.roadsOpen, { state.roadsOpen = it },
                    Modifier.onPlaced { state.roadsAt = it.positionInParent().y.roundToInt() },
                    title = Modifier.heard(OverviewTop.ROADS), change = Modifier.heard(OverviewTop.COMPARISON),
                ) { peak ->
                    survey?.let { map -> scope.launch { if (progress.openQueue(peak, map)) leave() } }
                }
            }
            if (current.delays.isNotEmpty()) WorstJunctions(current.delays, guide)
            if (current.scenario.isNotEmpty()) Scenario(current)
        }
        val card = current.card
        if (card != null && card.guide.isNotEmpty()) {
            Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ReportHeader("Next step")
                GuideItems(progress, card.guide, stops = true, leave, take)
            }
        }
        current.objective?.let { ObjectiveCard(it, guide) }
        LandButton(progress, sheets, back = reopen)
        val mission = current.mission
        if (mission != null && card != null) {
            MissionCard(card, take)
            Rewards(mission.next, state.reading?.unlocks.orEmpty())
            ReportToggle("Show map hints", hints.shown, hints::show)
        } else {
            BasicText("Missions are off with unlimited buildings.", style = reportBody)
        }
    }
}

// The pages behind the overview, and the letters.
@Composable
private fun Places(progress: Progress, town: TownProgress, sheets: Sheets, back: () -> Unit, leave: () -> Unit) {
    Column(Modifier.reportCard()) {
        StatisticsLink(progress, sheets, back, leave)
        if (!town.freeBuild) {
            ReportLink("City finances", ProgressGlyphs.LEDGER) {
                sheets.show("City finances") { CityFinances(progress, back) }
            }
        }
        LettersLink(progress.inspection, leave)
    }
}

// The scenario that the town plays, and whether its first level is done.
@Composable
private fun Scenario(town: TownProgress) {
    val completed = town.level > 1u && town.mission != null
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
        GlyphImage(if (completed) ProgressGlyphs.DONE else ProgressGlyphs.FLAG, size = 18.dp)
        BasicText(scenarioName(town.scenario) + if (completed) " · Complete" else "", style = heading)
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

// The way to the map tiles, in a town that has land to unlock.
@Composable
private fun LandButton(progress: Progress, sheets: Sheets, back: () -> Unit) {
    val map = progress.session.map ?: return
    if (!map.locked) return
    ReportLink("Map tiles", ProgressGlyphs.TILES, Modifier.reportCard(), map.landSummary) {
        showLand(progress, sheets, back)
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
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
            .clickable(onClickLabel = hint, role = Role.Button, onClick = open)
            .then(modifier),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(glyph, size = 18.dp)
        if (value == null) BasicText(title, Modifier.weight(1f), style = heading)
        else ReportRow(title, value, Modifier.weight(1f), style = heading, valueStyle = reportBody)
        GlyphImage(ProgressGlyphs.FORWARD, Modifier.padding(end = 2.dp), size = 12.dp)
    }
}
