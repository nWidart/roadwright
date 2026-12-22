package com.playroadwright.buildings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.HintLine
import com.playroadwright.caption
import com.playroadwright.game.tools.Hint
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.ring
import uniffi.roadwright_native.BuildingSite
import uniffi.roadwright_native.ChipTone
import uniffi.roadwright_native.PlacingChip

// What a building would mean where the finger holds it: homes in reach,
// how far its noise and air could go, and how its people would like the
// place. A refused place only says why.
@Composable
internal fun PlacingNote(site: BuildingSite, modifier: Modifier = Modifier) {
    val chips = site.placing?.chips.orEmpty()
    if (!site.allowed || chips.isEmpty()) {
        HintLine(Hint(chips.firstOrNull()?.text ?: site.note, refused = !site.allowed), modifier)
        return
    }
    Column(
        modifier.widthIn(max = 340.dp).background(paper, RoundedCornerShape(18.dp)).padding(horizontal = 12.dp, vertical = 6.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp), horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        BasicText(chips[0].text, style = caption.copy(fontWeight = FontWeight.Bold, textAlign = TextAlign.Center))
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            for (i in 1..chips.lastIndex) PlacingLabel(chips[i])
        }
    }
}

// The sign tells the kind without its colour.
@Composable
private fun PlacingLabel(chip: PlacingChip) = Row(
    Modifier.background(Color.White.copy(alpha = 0.75f), RoundedCornerShape(9.dp)).padding(horizontal = 7.dp, vertical = 3.dp),
    horizontalArrangement = Arrangement.spacedBy(3.dp), verticalAlignment = Alignment.CenterVertically,
) {
    val (glyph, colour) = when (chip.tone) {
        ChipTone.PLAIN -> null to ink
        ChipTone.SCORE -> face to Color(0xFF187054)
        ChipTone.AIR -> smoke to Color(0xFFB23A2E)
        ChipTone.NOISE -> speaker to Color(0xFF7A2FC0)
    }
    glyph?.let { GlyphImage(it, size = 12.dp, colour = colour) }
    BasicText(chip.text, style = caption.copy(color = colour, fontSize = 11.sp, fontWeight = FontWeight.Bold))
}

private val face = Glyph(
    ring(12f, 12f, 9f), floatArrayOf(8.5f, 9f, 8.5f, 10f), floatArrayOf(15.5f, 9f, 15.5f, 10f),
    floatArrayOf(7.5f, 14f, 9.5f, 16f, 12f, 16.7f, 14.5f, 16f, 16.5f, 14f))
private val smoke = Glyph(
    floatArrayOf(3f, 8f, 6f, 6f, 9f, 8f, 12f, 10f, 15f, 8f, 18f, 6f, 21f, 8f),
    floatArrayOf(3f, 16f, 6f, 14f, 9f, 16f, 12f, 18f, 15f, 16f, 18f, 14f, 21f, 16f))
private val speaker = Glyph(
    floatArrayOf(3f, 9f, 3f, 15f, 7f, 15f, 12f, 19f, 12f, 5f, 7f, 9f, 3f, 9f),
    floatArrayOf(15.5f, 9f, 16.7f, 12f, 15.5f, 15f), floatArrayOf(18.5f, 6f, 20.7f, 12f, 18.5f, 18f))
