package com.playroadwright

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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.playroadwright.game.Inspection
import com.playroadwright.game.LetterMark
import com.playroadwright.game.dollars
import com.playroadwright.game.guidance
import com.playroadwright.game.nextLetter
import com.playroadwright.game.pin
import com.playroadwright.game.readMark
import com.playroadwright.game.showLetterHome
import com.playroadwright.game.writerOf
import java.text.DecimalFormat
import uniffi.roadwright_native.LetterThanks
import uniffi.roadwright_native.ResidentLetter

private val bold = cardText.copy(fontWeight = FontWeight.Bold)
private val heartRed = Color(paint(0xd73558))

// The letter of the resident under inspection: what happened, what would
// help, and how far the town is from an answer.
@Composable
fun LetterDetails(inspection: Inspection, letter: ResidentLetter) {
    val words = letter.said.split(": ", limit = 2).last()
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        GlyphImage(Glyph.ENVELOPE, size = 16.dp)
        CardWords(
            "“${words.take(1).uppercase()}${words.drop(1)}”",
            cardText.copy(fontSize = cardText.fontSize * 15 / 13, fontWeight = FontWeight.Medium))
    }
    CardWords(letter.guidance)
    if (letter.needed > 0u) {
        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
            CardWords("${letter.quick} of ${letter.needed} quick drives in a row", bold)
            val share = (letter.quick.toFloat() / letter.needed.toFloat()).coerceIn(0f, 1f)
            Canvas(Modifier.fillMaxWidth().height(4.dp)) {
                val corner = CornerRadius(size.height / 2)
                drawRoundRect(ink.copy(alpha = 0.15f), cornerRadius = corner)
                drawRoundRect(ink, size = Size(size.width * share, size.height), cornerRadius = corner)
            }
            CardWords(
                "A quick drive takes at most ${DecimalFormat("0.##").format(letter.quickLimit)}× the time on " +
                    "empty roads. Late starts don’t count.")
            CardWords("Latest drive · ${DecimalFormat("0").format(letter.latest)} s")
            if (letter.reward > 0u) CardWords("Answering pays ${dollars(letter.reward.toInt(), signed = false)}.", bold)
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
            .semantics(mergeDescendants = true) { contentDescription = name }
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
        modifier.padding(horizontal = 8.dp).shadow(5.dp, RoundedCornerShape(22.dp), ambientColor = ink, spotColor = ink)
            .background(paper, RoundedCornerShape(22.dp)).padding(start = 12.dp, top = 12.dp, bottom = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        GlyphImage(Glyph.HEART, Modifier.padding(top = 2.dp), size = 18.dp, colour = heartRed)
        Column(Modifier.weight(1f).padding(top = 2.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            CardWords(heart.said, cardText.copy(fontSize = cardText.fontSize * 15 / 13))
            if (heart.paid > 0u) CardWords("${dollars(heart.paid.toInt(), signed = false)} paid", bold)
        }
        CardButton(Glyph.CLOSE, "Close thank-you", inspection::dismiss)
    }
}

// The letters and the thanks of the town, for the town overview: the
// next letter to read, then each thank-you. A tap closes the overview
// with `close` and shows the letter on the map.
@Composable
fun LettersLink(inspection: Inspection, close: () -> Unit) {
    val mail = inspection.letters
    mail.next?.let { next ->
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                .clickable(role = Role.Button, onClickLabel = "Show the next resident letter on the map") {
                    inspection.nextLetter()
                    close()
                },
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GlyphImage(Glyph.ENVELOPE, size = 16.dp)
            BasicText(if (mail.open.size == 1) "1 letter" else "${mail.open.size} letters", style = bold)
            BasicText(
                "Next · " + writerOf(next.said), Modifier.weight(1f), style = cardText.copy(textAlign = TextAlign.End),
                maxLines = 1, overflow = TextOverflow.Ellipsis)
            GlyphImage(Glyph.FORWARD, size = 12.dp)
        }
    }
    for (heart in mail.thanks) {
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) {
                inspection.readMark(LetterMark.Heart(heart))
                close()
            },
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GlyphImage(Glyph.HEART, size = 16.dp, colour = heartRed)
            BasicText("Thanks from " + writerOf(heart.said), Modifier.weight(1f), style = cardText)
            if (heart.paid > 0u) BasicText(dollars(heart.paid.toInt()), style = bold)
            GlyphImage(Glyph.FORWARD, size = 12.dp)
        }
    }
}
