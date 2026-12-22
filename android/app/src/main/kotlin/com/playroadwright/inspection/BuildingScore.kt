package com.playroadwright.inspection

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.largeFont
import com.playroadwright.paper
import uniffi.roadwright_native.BuildingMood
import uniffi.roadwright_native.BuildingNotes
import uniffi.roadwright_native.PanelFact

// The papers of a score, a drive and a mark, as in the web panel.
internal val goodPaper = Color(0xFFDEF1E4)
internal val fairPaper = Color(0xFFFFF1C4)
internal val badPaper = Color(0xFFFFE1DC)
internal val badInk = Color(0xFF8F1D12)
private val pendingPaper = Color(0xFFF0EEE4)

private val BuildingMood.paper: Color
    get() = when (this) {
        BuildingMood.PENDING -> pendingPaper
        BuildingMood.GOOD -> goodPaper
        BuildingMood.FAIR -> fairPaper
        BuildingMood.BAD -> badPaper
    }

private val BuildingMood.colour: Color
    get() = when (this) {
        BuildingMood.PENDING -> Color(0xFF747C90)
        BuildingMood.GOOD -> Color(0xFF22653E)
        BuildingMood.FAIR -> Color(0xFFF6C12C)
        BuildingMood.BAD -> Color(0xFFF2695C)
    }

// The score of a building out of 100, what it means and what takes the most
// from it.
@Composable
internal fun ScoreCard(notes: BuildingNotes) {
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier.fillMaxWidth().background(notes.mood.paper, shape).border(1.dp, ink.copy(alpha = 0.3f), shape)
            .padding(10.dp).semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // The ring grows with its number, up to what a card leaves.
        val size = 54.dp * LocalDensity.current.fontScale.coerceIn(1f, 1.5f)
        Box(
            Modifier.size(size).clearAndSetSemantics { contentDescription = "${notes.score} of 100" },
            contentAlignment = Alignment.Center,
        ) {
            Canvas(Modifier.size(size)) {
                val band = 7.dp.toPx()
                val radius = (this.size.minDimension - band) / 2
                drawCircle(paper)
                drawCircle(ink.copy(alpha = 0.15f), radius, style = Stroke(band))
                val inset = band / 2
                drawArc(
                    notes.mood.colour, -90f, 3.6f * notes.score.toInt(), useCenter = false,
                    topLeft = Offset(inset, inset),
                    size = Size(2 * radius, 2 * radius), style = Stroke(band))
            }
            BasicText(notes.score.toString(), style = cardBold.copy(fontSize = 15.sp))
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            CardWords(notes.scoreLabel, cardBold)
            CardWords(notes.verdict, heading)
            CardWords(notes.reason)
        }
    }
}

// Numbers above their labels, side by side. At a large font each takes a
// line of its own.
@Composable
internal fun Facts(facts: List<PanelFact>) {
    if (largeFont()) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            for (fact in facts) CardWords("${fact.value} ${fact.label}", cardBold)
        }
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        for (fact in facts) {
            Column(
                Modifier.weight(1f).background(ink.copy(alpha = 0.06f), RoundedCornerShape(10.dp))
                    .padding(horizontal = 4.dp, vertical = 6.dp).semantics(mergeDescendants = true) {},
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                BasicText(fact.value, style = heading.copy(textAlign = TextAlign.Center))
                BasicText(fact.label, style = cardText.copy(fontSize = 12.sp, textAlign = TextAlign.Center))
            }
        }
    }
}
