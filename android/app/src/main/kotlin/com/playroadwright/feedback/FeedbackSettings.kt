package com.playroadwright.feedback

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.caption
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.feedback.GameFeedback
import com.playroadwright.game.feedback.SoundMix
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.roads.ROAD
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.catalogueCard
import com.playroadwright.sun
import kotlin.math.roundToInt

// The sound settings, as the "Sound & haptics" section of the iOS
// settings: mute, the way to the four volumes and the music, haptics, and
// a button to try a road impact. The section does not scroll: the settings
// sheet holds it in its own scrolling column. "Volume & music" opens as a
// page of its own in the same sheet, and Back returns to the settings.
// Every change is saved at once.
@Composable
fun FeedbackSettings(feedback: GameFeedback, sheets: Sheets, modifier: Modifier = Modifier) {
    val mix = feedback.mix
    Column(modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Column(Modifier.fillMaxWidth().catalogueCard(false).padding(horizontal = 16.dp, vertical = 4.dp)) {
            Switch("Mute audio", speakerOffGlyph, mix.muted) { feedback.change { copy(muted = it) } }
            Divider()
            Row(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 52.dp)
                    .clickable(role = Role.Button) { showVolumes(feedback, sheets) },
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GlyphImage(slidersGlyph)
                BasicText("Volume & music", Modifier.weight(1f), style = setting)
                BasicText(percent(mix.master), style = setting.copy(color = ink.copy(alpha = 0.7f)))
                GlyphImage(chevronGlyph, size = 14.dp)
            }
            Divider()
            Switch("Haptic feedback", hapticsGlyph, mix.haptics) { feedback.change { copy(haptics = it) } }
        }
        BasicText(
            "Silent and vibrate modes silence game audio. Haptics work independently.",
            style = caption.copy(color = ink.copy(alpha = 0.75f), fontSize = 13.sp))
        val preview = mix.canPreview
        Row(
            Modifier.align(Alignment.CenterHorizontally).alpha(if (preview) 1f else 0.45f)
                .defaultMinSize(minHeight = 48.dp).background(sun, CircleShape)
                .clickable(preview, role = Role.Button) { feedback.play(Cue.ROAD_BUILT) }
                .padding(horizontal = 18.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GlyphImage(Glyph.ROAD, size = 18.dp)
            BasicText("Try road feedback", style = heading.copy(fontSize = 14.sp))
        }
    }
}

// Opens the volume page in place of the sheet that is open. Back, from the
// page or from the system, shows that sheet again, as tall as it was.
private fun showVolumes(feedback: GameFeedback, sheets: Sheets) {
    val settings = sheets.shown
    val tall = sheets.tall
    val title = sheets.title
    val back = { if (settings == null) sheets.close() else sheets.show(title, tall, settings) }
    sheets.show("Volume & music") {
        BackHandler(onBack = back)
        VolumeSettings(feedback, back)
    }
}

// The four levels and how often music plays. The levels can change while
// the game is muted. The page scrolls, as it fills the sheet alone.
@Composable
private fun VolumeSettings(feedback: GameFeedback, back: () -> Unit) {
    val mix = feedback.mix
    Column(
        Modifier.widthIn(max = 560.dp).verticalScroll(rememberScrollState()).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        // The arrow lines up with the page's edge. Its button reaches past it.
        Row(Modifier.offset(x = (-13).dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.size(44.dp).clickable(role = Role.Button, onClick = back)
                    .semantics { contentDescription = "Back" },
                contentAlignment = Alignment.Center,
            ) {
                GlyphImage(Glyph.BACK, size = 18.dp)
            }
            BasicText(
                "Volume & music", Modifier.semantics { heading() }, style = heading.copy(fontSize = 20.sp))
        }
        if (mix.muted) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                GlyphImage(speakerOffGlyph, size = 18.dp)
                BasicText("Audio is muted. You can still adjust the levels.", style = setting)
            }
        }
        Column(
            Modifier.fillMaxWidth().catalogueCard(false).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Level("Master", mix.master) { feedback.change { copy(master = it) } }
            Level("Effects", mix.effects) { feedback.change { copy(effects = it) } }
            Level("Ambience", mix.environment) { feedback.change { copy(environment = it) } }
            Level("Music", mix.music) { feedback.change { copy(music = it) } }
        }
        Column(
            Modifier.fillMaxWidth().catalogueCard(false).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                GlyphImage(musicGlyph)
                BasicText("Play music", style = setting)
            }
            FlowRow(
                Modifier.selectableGroup(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                for (frequency in SoundMix.Frequency.entries) {
                    val chosen = frequency == mix.frequency
                    BasicText(
                        frequency.title,
                        Modifier.defaultMinSize(minHeight = 44.dp)
                            .background(if (chosen) sun else ink.copy(alpha = 0.06f), CircleShape)
                            .selectable(chosen, role = Role.RadioButton) {
                                feedback.change { copy(frequency = frequency) }
                            }
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        style = caption.copy(
                            fontSize = 14.sp, fontWeight = if (chosen) FontWeight.Bold else FontWeight.Medium))
                }
            }
        }
    }
}

// A switch in a row, with a picture and its name. The whole row toggles.
@Composable
private fun Switch(name: String, glyph: Glyph, on: Boolean, change: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 52.dp)
            .toggleable(on, role = Role.Switch, onValueChange = change),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(glyph)
        BasicText(name, Modifier.weight(1f), style = setting)
        Box(
            Modifier.size(50.dp, 30.dp).background(if (on) sun else ink.copy(alpha = 0.16f), CircleShape)
                .border(1.dp, ink.copy(alpha = if (on) 0.5f else 0f), CircleShape).padding(3.dp),
            contentAlignment = if (on) Alignment.CenterEnd else Alignment.CenterStart,
        ) {
            Box(Modifier.size(24.dp).shadow(2.dp, CircleShape).background(Color.White, CircleShape))
        }
    }
}

// A level from 0 to 100% in steps of 5%. Tap or drag along it.
@Composable
private fun Level(name: String, value: Float, change: (Float) -> Unit) {
    val update by rememberUpdatedState(change)
    Column {
        // The slider below says both to a screen reader.
        Row(Modifier.clearAndSetSemantics { }) {
            BasicText(name, Modifier.weight(1f), style = setting)
            BasicText(percent(value), style = setting)
        }
        BoxWithConstraints(
            Modifier.fillMaxWidth().height(44.dp)
                .semantics {
                    contentDescription = name
                    stateDescription = percent(value)
                    progressBarRangeInfo = ProgressBarRangeInfo(value, 0f..1f, steps = 19)
                    setProgress { update(step(it)); true }
                }
                // A tap sets the level. A drag sets it once the finger moves
                // sideways, so a scroll that starts on the slider leaves it.
                .pointerInput(Unit) { detectTapGestures { update(level(it.x)) } }
                .pointerInput(Unit) {
                    detectHorizontalDragGestures(onDragStart = { update(level(it.x)) }) { change, _ ->
                        change.consume()
                        update(level(change.position.x))
                    }
                },
            contentAlignment = Alignment.CenterStart,
        ) {
            Canvas(Modifier.fillMaxWidth().padding(horizontal = 12.dp).height(4.dp)) {
                val middle = size.height / 2
                drawLine(
                    ink.copy(alpha = 0.15f), Offset(0f, middle), Offset(size.width, middle), size.height,
                    StrokeCap.Round)
                drawLine(ink, Offset(0f, middle), Offset(size.width * value, middle), size.height, StrokeCap.Round)
            }
            Box(
                Modifier.offset(x = (maxWidth - 24.dp) * value).size(24.dp).shadow(2.dp, CircleShape)
                    .background(Color.White, CircleShape))
        }
    }
}

private fun GameFeedback.change(update: SoundMix.() -> SoundMix) {
    mix = mix.update()
}

// The level under a finger on a slider. The middle of the knob follows it.
private fun PointerInputScope.level(x: Float): Float {
    val knob = 24.dp.toPx()
    return step((x - knob / 2) / (size.width - knob))
}

private val setting = heading.copy(fontSize = 15.sp, fontWeight = FontWeight.Medium)

// The nearest step of 5%.
private fun step(value: Float) = (value.coerceIn(0f, 1f) * 20).roundToInt() / 20f

private fun percent(value: Float) = "${(value * 100).roundToInt()}%"

// The glyphs of the sound settings.
private val speakerOffGlyph = Glyph(
    floatArrayOf(3f, 9f, 7f, 9f, 12f, 5f, 12f, 19f, 7f, 15f, 3f, 15f, 3f, 9f),
    floatArrayOf(15.5f, 9.5f, 20.5f, 14.5f), floatArrayOf(20.5f, 9.5f, 15.5f, 14.5f))
private val slidersGlyph = Glyph(
    floatArrayOf(4f, 7f, 20f, 7f), floatArrayOf(4f, 12f, 20f, 12f), floatArrayOf(4f, 17f, 20f, 17f),
    floatArrayOf(9f, 5f, 9f, 9f), floatArrayOf(16f, 10f, 16f, 14f), floatArrayOf(7f, 15f, 7f, 19f))
private val hapticsGlyph = Glyph(
    floatArrayOf(9f, 4f, 15f, 4f, 15f, 20f, 9f, 20f, 9f, 4f),
    floatArrayOf(5.5f, 8f, 3.5f, 12f, 5.5f, 16f), floatArrayOf(18.5f, 8f, 20.5f, 12f, 18.5f, 16f))
private val musicGlyph = Glyph(
    floatArrayOf(9f, 17f, 9f, 5f, 19f, 3f, 19f, 15f),
    floatArrayOf(9f, 17f, 7.5f, 15.5f, 5.5f, 16f, 5f, 18f, 6.5f, 19.5f, 8.5f, 19f, 9f, 17f),
    floatArrayOf(19f, 15f, 17.5f, 13.5f, 15.5f, 14f, 15f, 16f, 16.5f, 17.5f, 18.5f, 17f, 19f, 15f))
private val chevronGlyph = Glyph(floatArrayOf(9f, 5f, 16f, 12f, 9f, 19f))

