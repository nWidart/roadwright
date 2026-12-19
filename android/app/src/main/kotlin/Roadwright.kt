package com.playroadwright

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog

val ink = Color(paint(INK))
val paper = Color(0xFFFFFCF5)
val sun = Color(0xFFFFD84D)

// Digits all have one width, so a running clock does not shake.
val heading = TextStyle(color = ink, fontSize = 15.sp, fontWeight = FontWeight.Bold, fontFeatureSettings = "tnum")
val caption = TextStyle(color = ink, fontSize = 12.sp, fontFeatureSettings = "tnum")

// The whole screen: the map, with the clock and the budget at the top and
// the bar at the bottom. The map goes under the status bar, the cutout
// and the navigation bar. Everything else keeps clear of them.
@Composable
fun PlayView(model: PlayModel) {
    val session = model.session
    // Step the town for as long as it plays. A new speed starts the wait
    // for the next step again.
    LaunchedEffect(if (session.playing) session.speed else null) { session.play() }
    // A new status comes with every step. Only the balance pill reads it,
    // so nothing else is composed again 20 to 80 times a second.
    val ready by remember(session) { derivedStateOf { session.status != null } }
    Box(Modifier.fillMaxSize()) {
        TownSurface(session, model.lots, Modifier.fillMaxSize())
        Box(Modifier.fillMaxSize().safeDrawingPadding()) {
            if (ready && !session.loading) {
                Row(
                    Modifier.align(Alignment.TopCenter).widthIn(max = 420.dp).fillMaxWidth()
                        .padding(start = 10.dp, top = 6.dp, end = 10.dp),
                    horizontalArrangement = Arrangement.End,
                ) {
                    BarText {
                        TownBalance(session, Modifier.shadow(4.dp, CircleShape, ambientColor = ink, spotColor = ink))
                    }
                }
            }
            Column(
                Modifier.align(Alignment.BottomCenter).padding(start = 8.dp, end = 8.dp, bottom = 6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                if (session.loading) Spinner()
                if (ready) {
                    val bar = RoundedCornerShape(24.dp)
                    Box(
                        Modifier.shadow(5.dp, bar, ambientColor = ink, spotColor = ink).background(paper, bar)
                            .padding(6.dp),
                    ) {
                        BarText { PlaybackControls(session, enabled = !session.loading) }
                    }
                }
            }
        }
    }
    session.error?.let { message -> Alert(message) { session.error = null } }
}

// Text in the bars grows with the system font size, up to the size they
// have room for. iOS stops its bars at the same size.
@Composable
private fun BarText(content: @Composable () -> Unit) {
    val density = LocalDensity.current
    val capped = Density(density.density, minOf(density.fontScale, 1.35f))
    CompositionLocalProvider(LocalDensity provides capped, content = content)
}

// A town is on its way in.
@Composable
private fun Spinner() {
    val turn by rememberInfiniteTransition()
        .animateFloat(0f, 360f, infiniteRepeatable(tween(900, easing = LinearEasing)))
    Box(
        Modifier.background(paper, CircleShape).padding(8.dp).semantics { contentDescription = "Opening the town" },
    ) {
        Canvas(Modifier.size(20.dp)) {
            drawArc(ink, turn, 270f, useCenter = false, style = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round))
        }
    }
}

// Something went wrong, in the game's own words.
@Composable
private fun Alert(message: String, dismiss: () -> Unit) {
    Dialog(onDismissRequest = dismiss) {
        Column(
            Modifier.background(paper, RoundedCornerShape(20.dp)).padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            BasicText("Roadwright", style = heading.copy(fontSize = 17.sp))
            BasicText(message, style = heading.copy(fontWeight = FontWeight.Normal))
            BasicText(
                "OK",
                Modifier.align(Alignment.End).background(sun, CircleShape)
                    .clickable(role = Role.Button, onClick = dismiss).padding(horizontal = 20.dp, vertical = 12.dp),
                style = heading,
            )
        }
    }
}
