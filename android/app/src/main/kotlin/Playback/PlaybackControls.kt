package com.playroadwright

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.Session
import com.playroadwright.game.budgetLabel
import uniffi.roadwright_native.Status

// The town's money over its clock, in the pill at the top of the screen.
@Composable
fun TownBalance(status: Status, modifier: Modifier = Modifier) {
    val budget = status.budgetLabel
    Column(
        modifier.defaultMinSize(minHeight = 48.dp).background(paper, CircleShape).padding(horizontal = 12.dp)
            .width(84.dp).clearAndSetSemantics { contentDescription = "$budget, ${status.clock}" },
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        BasicText(budget, style = heading, maxLines = 1, autoSize = TextAutoSize.StepBased(11.sp, heading.fontSize))
        // Show as much of the clock as fits: all of it, a short day, or
        // only the time.
        val measurer = rememberTextMeasurer()
        val room = with(LocalDensity.current) { 84.dp.roundToPx() }
        val clock = remember(status.clock, room, measurer) {
            listOf(status.clock, status.clock.replace("Day ", "D"))
                .firstOrNull { measurer.measure(it, caption, maxLines = 1).size.width <= room }
                ?: status.clock.takeLast(5)
        }
        BasicText(clock, style = caption, maxLines = 1)
    }
}

// Play or Pause, and the speed beside it.
@Composable
fun PlaybackControls(session: Session, enabled: Boolean, changeSpeed: () -> Unit, modifier: Modifier = Modifier) {
    Box(modifier.background(ink.copy(alpha = 0.07f), CircleShape), contentAlignment = Alignment.Center) {
        Row {
            val playing = session.playing
            Box(
                Modifier.size(48.dp).clickable(enabled, role = Role.Button) {
                    session.playing = !session.playing
                    if (!session.playing) session.save()
                }.padding(start = 5.dp).semantics { contentDescription = if (playing) "Pause" else "Play" },
                contentAlignment = Alignment.Center,
            ) {
                Canvas(Modifier.size(14.dp)) {
                    if (playing) {
                        val bar = Size(size.width * 0.32f, size.height)
                        val round = CornerRadius(bar.width / 4)
                        drawRoundRect(ink, Offset.Zero, bar, round)
                        drawRoundRect(ink, Offset(size.width - bar.width, 0f), bar, round)
                    } else {
                        drawPath(
                            Path().apply {
                                moveTo(size.width * 0.1f, 0f)
                                lineTo(size.width, size.height / 2)
                                lineTo(size.width * 0.1f, size.height)
                                close()
                            },
                            ink)
                    }
                }
            }
            val speed = session.speed
            Box(
                Modifier.size(48.dp)
                    .clickable(enabled, "Play at ${speed.next.rate}×", Role.Button, onClick = changeSpeed)
                    .padding(end = 5.dp)
                    .clearAndSetSemantics {
                        contentDescription = "Playback speed"
                        stateDescription = "${speed.rate}×"
                    },
                contentAlignment = Alignment.Center,
            ) {
                BasicText("${speed.rate}×", style = heading)
            }
        }
        Box(Modifier.width(1.dp).height(16.dp).background(ink.copy(alpha = 0.16f)))
    }
}
