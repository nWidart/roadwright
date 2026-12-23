package com.playroadwright.junctions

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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.inspection.LESS
import com.playroadwright.largeFont
import com.playroadwright.playback.PlaybackControls
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.ring
import com.playroadwright.sun
import uniffi.roadwright_native.LightsNow
import uniffi.roadwright_native.PhaseNow
import uniffi.roadwright_native.SignalStage

// The phase that has the lights, with the clock beside it. The town goes on
// behind the panel, and it has to run to be measured.
@Composable
internal fun SignalStatus(session: Session, lights: LightsNow) {
    val box = Modifier.fillMaxWidth().background(ink.copy(alpha = 0.06f), RoundedCornerShape(16.dp))
        .padding(start = 12.dp, end = 6.dp, top = 6.dp, bottom = 6.dp)
    val words = @Composable { modifier: Modifier ->
        Row(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(lights.stage.glyph, size = 24.dp, colour = lights.stage.colour)
            // The seconds stay with their unit.
            BasicText(lights.current.replace(" s left", "\u00A0s\u00A0left"), style = heading)
        }
    }
    val clock = @Composable { PlaybackControls(session, enabled = !session.loading) }
    if (largeFont()) {
        Column(box, verticalArrangement = Arrangement.spacedBy(8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            words(Modifier.fillMaxWidth())
            clock()
        }
    } else {
        Row(box, horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            words(Modifier.weight(1f))
            clock()
        }
    }
}

// The seconds left, on the button of the phase that has the lights. Every
// button keeps the room, so none jumps when its turn comes.
@Composable
internal fun SecondsLeft(lights: LightsNow, phase: Int) {
    val now = lights.phases.getOrNull(phase)?.active == true
    Row(
        if (now) Modifier else Modifier.alpha(0f).clearAndSetSemantics {},
        horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(lights.stage.glyph, size = 12.dp)
        ChoiceText("${lights.left} s left", caption.copy(fontWeight = FontWeight.Bold))
    }
}

// How well traffic uses the green of a phase, now and before a new timing.
@Composable
internal fun SignalFigures(now: PhaseNow, sample: String) {
    Column(
        Modifier.fillMaxWidth().background(ink.copy(alpha = 0.06f), RoundedCornerShape(16.dp)).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        BasicText(now.queue, style = caption)
        BasicText(now.green, style = caption)
        now.used?.let { used ->
            // The words above say the same.
            Box(Modifier.fillMaxWidth().height(6.dp).background(ink.copy(alpha = 0.16f), CircleShape)) {
                Box(
                    Modifier.fillMaxWidth((used / 100).coerceIn(0.0, 1.0).toFloat()).height(6.dp)
                        .background(SignalStage.GREEN.colour, CircleShape))
            }
        }
        BasicText(now.share, style = caption)
        if (now.before.isNotEmpty()) {
            BasicText(
                now.before,
                Modifier.fillMaxWidth().background(sun.copy(alpha = 0.35f), RoundedCornerShape(10.dp)).padding(8.dp),
                style = caption)
        }
        BasicText(sample, style = caption.copy(color = ink.copy(alpha = 0.75f)))
        var open by rememberSaveable { mutableStateOf(false) }
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).clickable(role = Role.Button) { open = !open }
                .semantics { stateDescription = if (open) "Expanded" else "Collapsed" },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BasicText("How to read the lights", Modifier.weight(1f), style = caption.copy(fontWeight = FontWeight.Bold))
            GlyphImage(if (open) Glyph.MORE else Glyph.LESS, size = 16.dp)
        }
        if (open) {
            BasicText(
                "Peak counts vehicles waiting below 1 m/s. Green use counts traffic crossing at 1 m/s or faster. Edits reset live readings.",
                style = caption)
        }
    }
}

// The sign tells the stage without its colour.
private val SignalStage.glyph: Glyph
    get() = when (this) {
        SignalStage.GREEN -> go
        SignalStage.AMBER -> soon
        SignalStage.ALL_RED -> JunctionGlyphs.NO_SIGN
    }

private val SignalStage.colour: Color
    get() = when (this) {
        SignalStage.GREEN -> Color(0xFF127349)
        SignalStage.AMBER -> Color(0xFF995C05)
        SignalStage.ALL_RED -> Color(0xFFB82924)
    }

private val go = Glyph(ring(12f, 12f, 9f), floatArrayOf(12f, 17f, 12f, 7.5f), floatArrayOf(8.5f, 11f, 12f, 7.5f, 15.5f, 11f))
private val soon = Glyph(ring(12f, 12f, 9f), floatArrayOf(12f, 7f, 12f, 13f), floatArrayOf(12f, 16.6f, 12f, 16.8f))
