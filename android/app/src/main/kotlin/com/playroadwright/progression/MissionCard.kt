package com.playroadwright.progression

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.playroadwright.game.accounts.percent
import com.playroadwright.game.accounts.wholeNumber
import com.playroadwright.game.progression.MissionGoal
import com.playroadwright.game.progression.Progress
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.shared.Divider
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import uniffi.roadwright_native.MissionProgress
import uniffi.roadwright_native.NextStep

// The goals of the level, each with the step that helps it along when
// there is one. Ported from the iOS MissionCard.
@Composable
internal fun MissionCard(
    crossing: Boolean,
    mission: MissionProgress,
    step: (MissionGoal) -> NextStep?,
    resolve: (MissionGoal) -> Unit,
) {
    // The steps Android can take so far.
    val target = { goal: MissionGoal -> step(goal)?.takeIf(Progress::guides) }
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        ReportHeader("Goals")
        mission.challenge?.let { challenge ->
            if (crossing && target(MissionGoal.Challenge) != null) {
                Row(
                    Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).background(sun, CircleShape)
                        .clickable(
                            onClickLabel = "Show the worker and their job across the river", role = Role.Button,
                        ) { resolve(MissionGoal.Challenge) }
                        .padding(horizontal = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    BasicText("Follow worker", Modifier.weight(1f), style = heading)
                    BasicText("${challenge.tally} arrived", style = heading)
                }
            } else {
                Goal(target, resolve, MissionGoal.Challenge, challenge.goal, challenge.tally, challenge.done)
            }
        }
        if (crossing) {
            BasicText(
                "Each worker counts once across all days, even if late. Daily results count only on-time shifts.",
                style = reportBody)
            ReportDisclosure({ BasicText("Other level goals", this, style = reportBody) }) {
                Requirements(mission, target, resolve)
            }
        } else {
            Requirements(mission, target, resolve)
        }
    }
}

@Composable
private fun Requirements(mission: MissionProgress, target: (MissionGoal) -> NextStep?, resolve: (MissionGoal) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Goal(
            target, resolve, MissionGoal.Placement, "Buildings placed",
            "${mission.total - mission.unplaced}/${mission.total}", mission.unplaced == 0u)
        Goal(
            target, resolve, MissionGoal.Trips, "New buildings with a trip", "${mission.completed}/${mission.total}",
            mission.total > 0u && mission.completed == mission.total)
        for (item in mission.waiting) {
            Detail(target, resolve, MissionGoal.Waiting(item.reason), item.reason, wholeNumber(item.count.toLong()))
        }
        Divider()
        Measurement(mission, target, resolve, MissionGoal.Flow, "traffic flow", mission.flow, mission.targetFlow)
        Measurement(
            mission, target, resolve, MissionGoal.Satisfaction, "building satisfaction", mission.satisfaction,
            mission.targetSatisfaction)
        for (loss in mission.penalties) {
            Detail(target, resolve, MissionGoal.Penalty(loss.reason), loss.reason, "−" + percent(loss.impact))
        }
        if (mission.flow == null) {
            BasicText("Traffic and satisfaction count once trips are measured at this level.", style = reportFootnote)
        } else if (mission.hold > 0) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                BasicText("Level up · ${percent(mission.hold, digits = 0)}", style = heading)
                Box(Modifier.fillMaxWidth().height(4.dp).background(ink.copy(alpha = 0.12f), CircleShape)) {
                    Box(Modifier.fillMaxWidth(mission.hold.coerceIn(0f, 1f)).height(4.dp).background(ink, CircleShape))
                }
            }
        }
    }
}

@Composable
private fun Measurement(
    mission: MissionProgress,
    target: (MissionGoal) -> NextStep?,
    resolve: (MissionGoal) -> Unit,
    row: MissionGoal,
    title: String,
    value: Float?,
    goal: Float,
) = Goal(
    target, resolve, row, "${percent(goal, digits = 0)} $title", value?.let { percent(it) } ?: "Pending",
    mission.flow != null && value != null && value >= goal)

@Composable
private fun Goal(
    target: (MissionGoal) -> NextStep?,
    resolve: (MissionGoal) -> Unit,
    row: MissionGoal,
    title: String,
    value: String,
    done: Boolean,
) = Action(target, resolve, row) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(
            if (done) ProgressGlyphs.DONE else ProgressGlyphs.RING,
            Modifier.semantics { contentDescription = if (done) "Complete" else "In progress" }, size = 18.dp)
        // The value is bold, as on iOS.
        ReportRow(title, value, Modifier.weight(1f), valueStyle = heading)
    }
}

@Composable
private fun Detail(
    target: (MissionGoal) -> NextStep?,
    resolve: (MissionGoal) -> Unit,
    row: MissionGoal,
    title: String,
    value: String,
) = Action(target, resolve, row) {
    ReportRow(
        title, value, modifier = Modifier.padding(start = 26.dp),
        style = reportFootnote.copy(color = ink.copy(alpha = 0.78f)))
}

// A row that takes its step when tapped, with a scope at its end. Either
// way a screen reader reads the row as one, and the button by its words.
@Composable
private fun Action(
    target: (MissionGoal) -> NextStep?,
    resolve: (MissionGoal) -> Unit,
    row: MissionGoal,
    content: @Composable () -> Unit,
) {
    val step = target(row)
    if (step == null) {
        Box(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}) { content() }
        return
    }
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
            .clickable(onClickLabel = hint(step, row.showPeople), role = Role.Button) { resolve(row) },
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f)) { content() }
        GlyphImage(ProgressGlyphs.SCOPE, size = 18.dp)
    }
}

private fun hint(target: NextStep, people: Boolean): String = when (target) {
    is NextStep.Place -> "Select an unplaced building"
    is NextStep.Resident -> "Inspect the commuter"
    is NextStep.Locate -> "Show the worst junction on the map"
    else -> if (people) "Show people at this building" else "Inspect the affected building"
}
