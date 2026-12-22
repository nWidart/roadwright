package com.playroadwright.progression

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.shared.GlyphImage
import uniffi.roadwright_native.GoalCard
import uniffi.roadwright_native.GoalRow
import uniffi.roadwright_native.GoalTone
import uniffi.roadwright_native.GuideStep

// The goals of the level in the words of the web, each with the step that
// helps it along when there is one.
@Composable
internal fun MissionCard(card: GoalCard, take: (GuideStep) -> Unit) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) { ReportHeader("Goals") }
            BasicText(card.crossing.ifEmpty { card.badge }, style = heading)
        }
        for (row in card.rows) Goal(row, take)
        if (card.otherRows.isNotEmpty()) {
            ReportDisclosure({ BasicText("Other level goals", this, style = reportBody) }) {
                for (row in card.otherRows) Goal(row, take)
            }
        }
    }
}

@Composable
private fun Goal(row: GoalRow, take: (GuideStep) -> Unit) {
    when (row) {
        is GoalRow.Goal -> Action(row.show, "Show ${row.label}", take) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                GlyphImage(
                    if (row.done) ProgressGlyphs.DONE else ProgressGlyphs.RING,
                    Modifier.semantics { contentDescription = if (row.done) "Complete" else "In progress" }, size = 18.dp)
                ReportRow(
                    row.label, row.value, Modifier.weight(1f), valueStyle = heading.copy(color = row.tone.colour))
            }
        }
        is GoalRow.Part -> Action(row.show, row.showLabel, take) {
            ReportRow(
                row.label, row.value, Modifier.padding(start = 26.dp),
                style = reportFootnote.copy(color = ink.copy(alpha = 0.78f)))
        }
        is GoalRow.Note -> BasicText(row.text, Modifier.padding(start = 26.dp), style = reportFootnote)
        is GoalRow.Button -> Pill(row.action.label, row.action.primary) { take(row.action.step) }
    }
}

internal val GoalTone.colour: Color
    get() = when (this) {
        GoalTone.PLAIN -> ink
        GoalTone.GOOD -> Color(0xFF256B3A)
        GoalTone.WARNING -> Color(0xFF9A3B12)
    }

// A row that takes its step when tapped, with a scope at its end. Either
// way a screen reader reads the row as one, and the button by its words.
@Composable
private fun Action(step: GuideStep?, hint: String, take: (GuideStep) -> Unit, content: @Composable () -> Unit) {
    if (step == null) {
        Box(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}) { content() }
        return
    }
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
            .clickable(onClickLabel = hint, role = Role.Button) { take(step) },
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f)) { content() }
        GlyphImage(ProgressGlyphs.SCOPE, size = 18.dp)
    }
}
