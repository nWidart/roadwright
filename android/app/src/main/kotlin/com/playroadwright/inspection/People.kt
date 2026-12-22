package com.playroadwright.inspection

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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.inspection.BuildingReport
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.inspection.PersonRow
import com.playroadwright.ink
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import uniffi.roadwright_native.BuildingNotes
import uniffi.roadwright_native.DrivePace
import uniffi.roadwright_native.PersonNotes

// Who lives or works in a building, those worst off first. A tap on one
// opens the resident.
@Composable
internal fun People(inspection: Inspection, building: BuildingReport, notes: BuildingNotes, rows: List<PersonRow>) {
    Facts(notes.facts)
    if (rows.isEmpty()) CardWords(if (building.residents) "Nobody lives here yet." else "Nobody works here yet.")
    for (row in rows) key(row.person.id) {
        Divider()
        PersonLine(row) { inspection.inspectPerson(row.person.id) }
    }
}

@Composable
private fun PersonLine(row: PersonRow, open: () -> Unit) {
    val person = row.person
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).clickable(role = Role.Button, onClick = open)
            .clearAndSetSemantics {
                contentDescription = row.notes.label + if (person.letter) " Has an open letter." else ""
            },
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Face(person.feeling)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                BasicText(person.name, style = cardBold)
                if (person.letter) {
                    BasicText(
                        "letter",
                        Modifier.background(sun, RoundedCornerShape(6.dp)).border(1.dp, ink, RoundedCornerShape(6.dp))
                            .padding(horizontal = 5.dp, vertical = 1.dp),
                        style = cardBold.copy(fontSize = 11.sp))
                }
            }
            BasicText(
                person.doing,
                style = if (person.stuck) cardText.copy(color = badInk, fontWeight = FontWeight.Bold) else cardText)
            BasicText(row.notes.feeling, style = cardText)
        }
        Drive(row.notes)
        GlyphImage(Glyph.FORWARD, size = 14.dp)
    }
}

// How long their drive takes against a quick one, on the paper of its pace.
@Composable
private fun Drive(notes: PersonNotes) {
    val shape = RoundedCornerShape(7.dp)
    val paper = when (notes.pace) {
        DrivePace.NONE -> Color.Transparent
        DrivePace.QUICK -> goodPaper
        DrivePace.SLOW -> fairPaper
        DrivePace.BAD -> badPaper
    }
    BasicText(
        notes.drive,
        Modifier.background(paper, shape).border(1.dp, ink.copy(alpha = if (notes.pace == DrivePace.NONE) 0.2f else 0.4f), shape)
            .padding(horizontal = 6.dp, vertical = 2.dp),
        style = cardBold.copy(fontSize = 12.sp, color = if (notes.pace == DrivePace.BAD) badInk else ink))
}

// The face of a feeling, as the web draws it. The words beside it say the
// same.
@Composable
private fun Face(feeling: String) {
    val lines = remember(feeling) { PathParser().parsePathString(lines(feeling)).toPath() }
    val smile = remember(feeling) {
        if (feeling == "happy") PathParser().parsePathString("M6.6 12.2q4.4 5.2 8.8 0z").toPath() else Path()
    }
    Canvas(Modifier.size(24.dp)) {
        scale(size.width / 22, Offset.Zero) {
            drawCircle(skin(feeling), 9.5f, Offset(11f, 11f))
            drawCircle(ink, 9.5f, Offset(11f, 11f), style = Stroke(1.6f))
            drawPath(lines, ink, style = Stroke(1.5f, cap = StrokeCap.Round))
            drawPath(smile, ink)
            for (eye in eyes(feeling)) drawCircle(ink, 1.1f, eye)
        }
    }
}

private fun skin(feeling: String) = when (feeling) {
    "happy" -> Color(0xFF8FD17A)
    "all-right" -> sun
    "bored" -> Color(0xFFA9C3E6)
    else -> Color(0xFFF2695C)
}

private fun lines(feeling: String) = when (feeling) {
    "happy" -> "M6.6 8.9q1.1-1.3 2.2 0M13.2 8.9q1.1-1.3 2.2 0"
    "all-right" -> "M7.4 13.4q3.6 2.4 7.2 0"
    "bored" -> "M6.4 9.2h2.8M12.8 9.2h2.8M7.8 14.2h6.4"
    // Worried: brows up in the middle, and a frown.
    else -> "M6.2 8.2l2.6-1.1M15.8 8.2l-2.6-1.1M7.4 15.2q3.6-2.8 7.2 0"
}

private fun eyes(feeling: String) = when (feeling) {
    "all-right" -> listOf(Offset(7.8f, 9f), Offset(14.2f, 9f))
    "happy", "bored" -> emptyList()
    else -> listOf(Offset(7.9f, 10.2f), Offset(14.1f, 10.2f))
}
