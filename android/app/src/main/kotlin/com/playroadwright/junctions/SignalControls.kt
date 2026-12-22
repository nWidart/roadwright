package com.playroadwright.junctions

import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.junctions.entries
import com.playroadwright.game.junctions.label
import com.playroadwright.game.junctions.serves
import com.playroadwright.game.junctions.turnSummary
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.progression.reportFootnote
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import uniffi.roadwright_native.JunctionEdit
import uniffi.roadwright_native.JunctionView

// The Lights tab: lights on or off, then the phases. Pick a phase to see
// what it lets through, change its green, tap a lane to change its
// light, move or delete it, or go back to the automatic phases. Ported
// from the iOS SignalControls. `edit` answers whether it sent the edit.
// While they show, the lights are read as the town goes on.
// The chosen phase follows only an edit that was sent, as one tapped
// while the panel is busy is dropped.
@Composable
internal fun SignalControls(session: Session, junction: JunctionView, tool: JunctionTool) {
    val edit = tool::change
    val activity = LocalActivity.current
    DisposableEffect(junction.node, junction.lit) {
        if (junction.lit) tool.watchLights()
        // A turn of the phone makes the screen again with the lights open.
        onDispose { if (activity?.isChangingConfigurations != true) tool.leaveLights() }
    }
    val lights = tool.lights
    var selected by rememberSaveable { mutableIntStateOf(0) }
    JunctionSwitch("Traffic lights", null, junction.lit, enabled = junction.canLight) { on ->
        if (edit(JunctionEdit.Lights(on))) selected = 0
    }
    val centred = heading.copy(textAlign = TextAlign.Center)
    if (!junction.canLight) {
        BasicText(if (junction.motorway) "Use the street end of the ramp." else "Lights need at least three roads.", style = centred)
        return
    }
    if (!junction.lit) {
        JunctionDiagram(junction, null, null, showsSigns = true, Modifier.fillMaxWidth().height(190.dp))
        BasicText(
            "Turn on lights for automatic phases. Adjust each green or choose the lanes yourself.",
            Modifier.fillMaxWidth(), style = centred.copy(fontWeight = FontWeight.Normal))
        return
    }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        BasicText("Cycle · ${junction.cycle} s", Modifier.weight(1f), style = heading)
        Row(
            Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) {
                if (edit(JunctionEdit.AddPhase)) selected = junction.phases.size
            },
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GlyphImage(JunctionGlyphs.PLUS, size = 18.dp)
            BasicText("Add phase", style = heading)
        }
    }
    lights?.let { SignalStatus(session, it) }
    if (junction.phases.isNotEmpty()) {
        val index = minOf(selected, junction.phases.size - 1)
        val phase = junction.phases[index]
        val number = index.toUInt()
        JunctionGrid(if (lights == null) 66.dp else 78.dp, junction.phases.indices.toList()) { i ->
            Column(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
                    .junctionChoice(index == i, RoundedCornerShape(12.dp), Role.Tab) { selected = i }
                    .padding(vertical = 4.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                ChoiceText("Phase ${i + 1}", caption.copy(fontWeight = FontWeight.Bold))
                ChoiceText("${junction.phases[i].seconds} s", caption)
                lights?.let { SecondsLeft(it, i) }
            }
        }
        JunctionDiagram(junction, null, phase, showsSigns = false, Modifier.fillMaxWidth().height(174.dp)) {
            edit(JunctionEdit.Toggle(number, it.id))
        }
        BasicText(phase.name, Modifier.fillMaxWidth(), style = centred)
        BasicText(phase.turnSummary, style = reportFootnote)
        if (0u in phase.turns) {
            BasicText("U-turns give way. Each lane can use only its connected exits.", style = caption)
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Step(JunctionGlyphs.MINUS, "Shorter phase", phase.seconds > 4u) {
                edit(JunctionEdit.Green(number, maxOf(4u, phase.seconds - 2u)))
            }
            BasicText("${phase.seconds} s", style = heading)
            Step(JunctionGlyphs.PLUS, "Longer phase", phase.seconds < 60u) {
                edit(JunctionEdit.Green(number, phase.seconds + 2u))
            }
        }
        if (phase.clash) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                GlyphImage(JunctionGlyphs.WARNING, size = 18.dp, colour = junctionRed)
                BasicText("Crossing traffic shares this green.", style = heading.copy(color = junctionRed))
            }
        }
        BasicText(
            "Tap a lane to change its light. Directions show where traffic comes from. Lane 1 is by the right kerb.",
            style = caption)
        if (phase.movements.any { !it.protected }) BasicText("Dashed green turns give way.", style = caption)
        JunctionGrid(104.dp, junction.entries) { lane ->
            val on = phase.serves(lane.id)
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).background(ink.copy(alpha = 0.05f), CircleShape)
                    .clickable(role = Role.Button) { edit(JunctionEdit.Toggle(number, lane.id)) }
                    .semantics { stateDescription = if (on) "Green" else "Red" },
                horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(11.dp).background(if (on) junctionGreen else junctionRed, CircleShape))
                BasicText(lane.label, style = caption.copy(fontWeight = FontWeight.Bold))
            }
        }
        lights?.phases?.getOrNull(index)?.let { SignalFigures(it, lights.sample) }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Step(JunctionGlyphs.EARLIER, "Move phase earlier", index > 0) {
                if (edit(JunctionEdit.Move(number, true))) selected = index - 1
            }
            Step(JunctionGlyphs.LATER, "Move phase later", index + 1 < junction.phases.size) {
                if (edit(JunctionEdit.Move(number, false))) selected = index + 1
            }
            Spacer(Modifier.weight(1f))
            JunctionButton("Delete phase", enabled = junction.phases.size > 1) {
                if (edit(JunctionEdit.Remove(number))) selected = maxOf(0, index - 1)
            }
        }
    }
    if (junction.manual) {
        JunctionButton("Restore automatic phases") {
            if (edit(JunctionEdit.Automatic)) selected = 0
        }
    }
}

// A button of 44 points with a glyph and a name for TalkBack.
@Composable
private fun Step(glyph: Glyph, name: String, enabled: Boolean, action: () -> Unit) {
    Box(
        Modifier.size(44.dp).clickable(enabled, role = Role.Button, onClick = action)
            .semantics { contentDescription = name }.alpha(if (enabled) 1f else 0.32f),
        contentAlignment = Alignment.Center,
    ) {
        GlyphImage(glyph, size = 18.dp)
    }
}
