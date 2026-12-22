package com.playroadwright.progression

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.game.accounts.tenths
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.words
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.shared.Divider
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import kotlin.math.roundToInt
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.Objective
import uniffi.roadwright_native.QueueAdvice
import uniffi.roadwright_native.TownProgress

// How long trips take, the worst queue and the worst junctions. Ported
// from the iOS TrafficResults.
@Composable
internal fun TrafficResults(
    town: TownProgress,
    queue: QueueAdvice?,
    guide: (NextStep) -> Unit,
    review: (QueueAdvice) -> Unit,
    // Shows the traffic flow at the queue, as iOS's Lane delay.
    laneDelay: ((QueueAdvice) -> Unit)? = null,
) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReportHeader("Commutes and deliveries")
        val ratio = town.commute
        if (ratio != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                GlyphImage(if (ratio > town.slows) ProgressGlyphs.WARNING else ProgressGlyphs.CAR, size = 18.dp)
                BasicText("${multiple(ratio)} as long as on empty roads", style = reportBody)
            }
            town.driveTime?.let { ReportRow("Completed trips", "${it.roundToInt()} s on average") }
            if (town.mission == null) {
                BasicText(
                    "Growth slows past ${multiple(town.slows)} and stops at ${multiple(town.stops)}.",
                    style = reportFootnote)
            }
        } else {
            BasicText("Waiting for commutes or deliveries.", style = reportBody)
        }
        if (town.mission == null) BasicText(town.growth, style = reportBody)
        // A made-up town has the same words with its road report.
        if (town.comparison.isNotEmpty() && (town.mission == null || town.objective != null)) {
            Divider()
            BasicText(town.comparison, style = heading)
        }
        queue?.let {
            Divider()
            ReportHeader("Queue at ${it.clock}")
            BasicText(it.evidence, style = reportBody)
            BasicText(it.idea, style = reportBody)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ReportButton("Junction lanes") { review(it) }
                laneDelay?.let { show -> ReportButton("Lane delay", ink.copy(alpha = 0.08f)) { show(it) } }
            }
        }
        if (town.delays.isNotEmpty()) {
            Divider()
            ReportHeader("Worst junctions")
            for ((index, delay) in town.delays.withIndex()) {
                Row(
                    Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                        .clickable(onClickLabel = "Show on the map", role = Role.Button) {
                            guide(NextStep.Locate(delay.x, delay.y))
                        }
                        .clearAndSetSemantics { contentDescription = "Junction ${index + 1}, ${delay.words}" },
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Rank(index + 1, delay.lost)
                    BasicText(delay.words, Modifier.weight(1f), style = heading)
                    GlyphImage(ProgressGlyphs.SCOPE, size = 18.dp)
                }
            }
        }
    }
}

private fun multiple(number: Float): String = tenths(number) + "×"

// Ten cars held up for a full minute fill the web game's ring.
@Composable
private fun Rank(number: Int, lost: Float) {
    val share = minOf(1f, lost / 600)
    val colour = if (share < 0.5f) RANK_LOW else if (share < 1) RANK_HIGH else RANK_FULL
    Box(Modifier.size(29.dp), contentAlignment = Alignment.Center) {
        Spacer(
            Modifier.size(29.dp).drawWithCache {
                val width = 4.dp.toPx()
                val inset = width / 2
                val ring = Stroke(width, cap = StrokeCap.Butt)
                onDrawBehind {
                    drawCircle(RANK_TRACK, size.minDimension / 2 - inset, style = ring)
                    drawArc(
                        colour, -90f, 360 * share, useCenter = false,
                        topLeft = Offset(inset, inset),
                        size = Size(size.width - width, size.height - width), style = ring)
                }
            },
        )
        BasicText("$number", style = caption.copy(fontWeight = FontWeight.Bold))
    }
}

private val RANK_LOW = Color(0xFFFF9500)
private val RANK_HIGH = Color(0xFFFF3B30)
private val RANK_FULL = Color(0xFFFF2D55)
private val RANK_TRACK = ink.copy(alpha = 0.12f)

// The step the game suggests next, with a button that takes it.
@Composable
internal fun ObjectiveCard(objective: Objective, guide: (NextStep) -> Unit) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        ReportHeader("Next step")
        BasicText(objective.text, style = reportBody)
        // Steps that need a tool Android does not have yet show no button.
        if (Progress.guides(objective.action)) {
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).background(sun, CircleShape)
                    .clickable(role = Role.Button) { guide(objective.action) }.padding(horizontal = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BasicText(action(objective.action), Modifier.weight(1f), style = heading)
                GlyphImage(ProgressGlyphs.ARROW, size = 18.dp)
            }
        }
    }
}

private fun action(step: NextStep): String = when (step) {
    NextStep.Road -> "Draw street"
    is NextStep.Place -> "Place building"
    NextStep.Access -> "Check trip access"
    NextStep.Logistics -> "Show Logistics"
    is NextStep.Inspect -> "Inspect building"
    is NextStep.Resident -> "Inspect resident"
    is NextStep.Locate -> "Show junction"
    NextStep.Run, NextStep.Wait -> "Run the clock"
}
