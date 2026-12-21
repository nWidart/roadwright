package com.playroadwright.progression

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.caption
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.mapHint
import com.playroadwright.heading
import com.playroadwright.paper
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.TownProgress

// The level at the top left, with a short hint at levels 1 and 2. It
// opens the goals. It hides while a tool is open or a reward shows, and
// in towns without missions. Ported from the iOS LevelButton.
@Composable
fun LevelButton(progress: Progress, open: () -> Unit, modifier: Modifier = Modifier) {
    // The level comes with the status, which changes with every step.
    val level by remember(progress) { derivedStateOf { progress.visibleLevel } }
    LevelCapsule(progress, level ?: return, open, modifier)
}

@Composable
private fun LevelCapsule(progress: Progress, level: UInt, open: () -> Unit, modifier: Modifier) {
    val session = progress.session
    val hints = levelHints()
    // Survey larger towns less often during playback. Early hints track
    // departures.
    val sample by remember(progress, level) {
        derivedStateOf {
            val status = session.status
            if (!hints.shown || progress.visibleLevel != level || status == null) null
            else if (session.playing) status.tick / (if (level <= 2u) 60u else 300u)
            else status.tick
        }
    }
    // A new map is a new town or an edit. Drop the hint of the last one, as
    // iOS does, and read its progress afresh.
    var town by remember(session.map) { mutableStateOf<TownProgress?>(null) }
    LaunchedEffect(sample, session.map) {
        if (sample == null) return@LaunchedEffect
        val map = session.map
        val next = progress.townProgress()
        if (session.map === map && next?.level == level) town = next
    }
    val current = town?.takeIf { sample != null && it.level == level }
    val hint = current?.mapHint?.let {
        if (!session.playing && current.objective?.action == NextStep.Run) "Play · $it" else it
    }
    val follow = current?.scenario == "river" && level == 1u && current.mission?.challenge?.action != null
    Row(
        modifier.defaultMinSize(minHeight = 48.dp).fillMaxHeight().background(paper, CircleShape)
            .clickable(onClickLabel = "Show goals and rewards", role = Role.Button, onClick = open)
            .padding(start = 7.dp, end = 14.dp, top = 5.dp, bottom = 5.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(32.dp).background(sun, CircleShape), contentAlignment = Alignment.Center) {
            GlyphImage(ProgressGlyphs.STAR, size = 16.dp)
        }
        Column {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                // Shrink a long title to three quarters, as iOS does, rather
                // than cut it.
                BasicText(
                    if (follow) "Level 1 · Follow worker" else "Level $level", Modifier.weight(1f, fill = false),
                    style = heading, maxLines = 1, autoSize = TITLE_SIZE)
                GlyphImage(ProgressGlyphs.FORWARD, size = 10.dp)
            }
            hint?.let {
                BasicText(
                    it, style = caption.copy(fontWeight = FontWeight.Medium, lineHeight = 14.sp), maxLines = 2,
                    overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

private val TITLE_SIZE = TextAutoSize.StepBased(minFontSize = heading.fontSize * 0.75f, maxFontSize = heading.fontSize)
