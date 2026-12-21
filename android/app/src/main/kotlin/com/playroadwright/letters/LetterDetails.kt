package com.playroadwright.letters

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.letters.LetterMark
import com.playroadwright.game.letters.guidance
import com.playroadwright.game.letters.nextLetter
import com.playroadwright.game.letters.pin
import com.playroadwright.game.letters.readMark
import com.playroadwright.game.letters.showLetterHome
import com.playroadwright.ink
import com.playroadwright.inspection.CardButton
import com.playroadwright.inspection.CardWords
import com.playroadwright.inspection.ENVELOPE
import com.playroadwright.inspection.HEART
import com.playroadwright.inspection.card
import com.playroadwright.inspection.cardBold
import com.playroadwright.inspection.cardQuote
import com.playroadwright.inspection.cardText
import com.playroadwright.inspection.rememberNumbers
import com.playroadwright.map.paint
import com.playroadwright.progression.ReportLink
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import uniffi.roadwright_native.LetterThanks
import uniffi.roadwright_native.ResidentLetter

private val heartRed = Color(paint(HEART))

// The letters of the town, as links in the town overview: the next open
// letter, then each thank-you. A tap closes the sheet and shows the pin.
// Ported from the iOS LettersLink.
@Composable
fun LettersLink(inspection: Inspection, close: () -> Unit) {
    val mail = inspection.letters
    mail.next?.let { next ->
        val count = mail.open.size
        ReportLink(
            if (count == 1) "1 letter" else "$count letters", Glyph.ENVELOPE, value = "Next · " + writerOf(next.said),
            hint = "Show the next resident letter on the map",
        ) {
            inspection.nextLetter()
            close()
        }
    }
    for (heart in mail.thanks) {
        ReportLink(
            "Thanks from " + writerOf(heart.said), Glyph.HEART,
            value = if (heart.paid > 0u) dollars(heart.paid.toInt()) else null,
        ) {
            inspection.readMark(LetterMark.Heart(heart))
            close()
        }
    }
}

// A letter starts with the name of its writer: "Name: words".
private fun writerOf(said: String) = said.substringBefore(":")

// The letter of the resident under inspection: what happened, what would
// help, and how far the town is from an answer.
@Composable
fun LetterDetails(inspection: Inspection, letter: ResidentLetter) {
    val words = letter.said.substringAfter(": ").replaceFirstChar { it.uppercase() }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        GlyphImage(Glyph.ENVELOPE, size = 16.dp)
        CardWords(
            "“$words”", cardQuote.copy(fontWeight = FontWeight.Medium))
    }
    CardWords(letter.guidance)
    if (letter.needed > 0u) {
        val numbers = rememberNumbers(2)
        val whole = rememberNumbers(0)
        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
            CardWords("${letter.quick} of ${letter.needed} quick drives in a row", cardBold)
            val share = (letter.quick.toFloat() / letter.needed.toFloat()).coerceIn(0f, 1f)
            Canvas(Modifier.fillMaxWidth().height(4.dp)) {
                val corner = CornerRadius(size.height / 2)
                drawRoundRect(ink.copy(alpha = 0.15f), cornerRadius = corner)
                drawRoundRect(ink, size = Size(size.width * share, size.height), cornerRadius = corner)
            }
            CardWords(
                "A quick drive takes at most ${numbers.format(letter.quickLimit)}× the time on " +
                    "empty roads. Late starts don’t count.")
            CardWords("Latest drive · ${whole.format(letter.latest)} s")
            if (letter.reward > 0u) CardWords("Answering pays ${dollars(letter.reward.toInt(), signed = false)}.", cardBold)
        }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        LetterAction("Pin", Glyph.SCOPE, "Show the problem on the map") {
            inspection.stopFollowing()
            inspection.focus(letter.pin)
            inspection.inspector = inspection.inspector.copy(expanded = false)
        }
        LetterAction("Home", Glyph.HOUSE) { inspection.showLetterHome(letter) }
        if (inspection.letters.open.size > 1) LetterAction("Next", Glyph.ENVELOPE, "Next letter", inspection::nextLetter)
    }
    Divider()
}

@Composable
private fun LetterAction(title: String, glyph: Glyph, name: String = title, action: () -> Unit) {
    Row(
        Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button, onClick = action)
            .clearAndSetSemantics { contentDescription = name }
            .padding(vertical = 4.dp)
            .border(1.dp, ink.copy(alpha = 0.3f), RoundedCornerShape(10.dp))
            .background(ink.copy(alpha = 0.06f), RoundedCornerShape(10.dp))
            .padding(horizontal = 12.dp, vertical = 7.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(glyph, size = 15.dp)
        BasicText(title, style = cardText.copy(fontWeight = FontWeight.SemiBold))
    }
}

// The thanks of a resident whose letter was answered.
@Composable
fun ThanksCard(inspection: Inspection, heart: LetterThanks, modifier: Modifier) {
    Row(
        modifier.padding(horizontal = 8.dp).card().padding(start = 12.dp, top = 12.dp, bottom = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        GlyphImage(Glyph.HEART, Modifier.padding(top = 2.dp), size = 18.dp, colour = heartRed)
        // The words scroll only when the bars leave the card too little
        // room, so otherwise a drag on it behaves as before.
        val scroll = rememberScrollState()
        Column(
            Modifier.weight(1f).verticalScroll(scroll, enabled = scroll.maxValue > 0).padding(top = 2.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            CardWords(heart.said, cardQuote)
            if (heart.paid > 0u) CardWords("${dollars(heart.paid.toInt())} paid", cardBold)
        }
        CardButton(Glyph.CLOSE, "Close thank-you", inspection::dismiss)
    }
}

