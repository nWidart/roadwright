package com.playroadwright

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.RoadOptions
import com.playroadwright.game.RoadPin
import com.playroadwright.game.Session
import com.playroadwright.game.StreetTool
import com.playroadwright.game.canElevate
import com.playroadwright.game.maxBusLanes
import kotlinx.coroutines.launch
import uniffi.roadwright_native.elevationLevel
import uniffi.roadwright_native.stepStreetRadius

// The sliders beside Done. They open the road options. A raised level or
// a reversed one-way road shows under them.
@Composable
fun RoadOptionsButton(session: Session, sheets: Sheets, tool: StreetTool) {
    val scope = rememberCoroutineScope()
    val options = tool.options
    val marks = (if (options.flipped) "← " else "") + (if (options.level > 0) "L${options.level}" else "")
    Column(
        Modifier.size(44.dp).background(ink.copy(alpha = 0.07f), CircleShape)
            .clickable(role = Role.Button) {
                session.cancelTouch()
                scope.launch {
                    // Finish any queued release before changing its options.
                    session.waitForInput()
                    if (session.tool === tool) sheets.show { RoadOptionsSheet(session, tool, sheets::close) }
                }
            }
            .semantics(mergeDescendants = true) {
                contentDescription = "Road options"
                stateDescription = RoadOptions.name(options.level) + if (options.flipped) ", reversed" else ""
            },
        verticalArrangement = Arrangement.spacedBy(1.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        GlyphImage(Glyph.SLIDERS, size = 16.dp)
        if (marks.isNotEmpty()) BasicText(marks, style = caption.copy(fontSize = 10.sp, fontWeight = FontWeight.Bold), maxLines = 1)
    }
}

// How the street tool draws: height, snapping, curves, bus lanes and the
// direction of a one-way road. It changes the open tool's options as the
// player taps, so closing it keeps drawing from the same pin.
@Composable
private fun RoadOptionsSheet(session: Session, tool: StreetTool, close: () -> Unit) {
    val options = tool.options
    fun change(next: RoadOptions) {
        tool.options = next
    }
    val held = options.holds
    val elevates = session.canElevate
    Column(Modifier.padding(start = 18.dp, end = 18.dp, top = 12.dp)) {
        Capped {
            Row(verticalAlignment = Alignment.CenterVertically) {
                BasicText("Road options", Modifier.weight(1f), style = heading.copy(fontSize = 17.sp))
                HistoryButtons(session)
                RoadPill("Done", sun, ink, onClick = close)
            }
        }
        Column(
            Modifier.padding(top = 10.dp).verticalScroll(rememberScrollState()).padding(bottom = 10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            BasicText(
                if (tool.start == null) "Start height" else "Next point from ${RoadOptions.name(options.startLevel)}",
                style = heading.copy(fontSize = 14.sp))
            RoadSegments(
                (0..2).map(RoadOptions::name), options.level, "Road height", enabled = elevates,
            ) { change(options.copy(level = it)) }
            if (elevates) {
                OptionHint("Change height after placing the pin to draw a ramp. Roads meet at the same height.")
            } else {
                OptionHint("Raised roads unlock at city level ${elevationLevel()}.")
            }
            Divider()
            RoadToggle("Snapping", options.assisted) { change(options.copy(assisted = it)) }
            RoadSegments(
                listOf("Short turn", "Wide curve"), if (options.shortTurn) 0 else 1, "Curve from a road end",
                enabled = !held,
            ) { change(options.copy(shortTurn = it == 0)) }
            RoadToggle("Smooth turns on tap", options.smoothTaps, enabled = !options.shortTurn && !held) {
                change(options.copy(smoothTaps = it))
            }
            OptionHint("Tap ahead to follow a road end. Turn off for straight lines.")
            RoadToggle("Hold radius", options.holding, enabled = options.assisted) { change(options.copy(holding = it)) }
            if (held) RadiusStepper(options.radius) { change(options.copy(radius = stepStreetRadius(options.radius, it))) }
            OptionHint(
                when {
                    !options.assisted -> "Turn on snapping to hold a radius."
                    options.holding -> "Tap or drag from a road end to follow this radius."
                    else -> "Drag from the pin at a road end to follow its curve."
                })
            val most = tool.road.maxBusLanes.toInt()
            if (most > 0) {
                Divider()
                BasicText("Bus lanes", style = heading.copy(fontSize = 14.sp, fontWeight = FontWeight.Medium))
                RoadSegments(
                    listOf("None", "Forward", "Both ways").take(most + 1), options.busLanes.toInt(), "Bus lanes",
                ) { change(options.copy(busLanes = it.toUByte())) }
            }
            if (tool.singleOneWay) {
                val open = options.pinKind == RoadPin.Kind.OPEN
                Divider()
                RoadToggle("Reverse traffic", options.flipped, enabled = !open) { change(options.copy(flipped = it)) }
                OptionHint(
                    when {
                        open -> "Start a new road to change direction."
                        options.flipped -> "Traffic runs back towards the pin."
                        else -> "Traffic follows your finger."
                    })
                RoadToggle("Add slip lane", options.slipLane) { change(options.copy(slipLane = it)) }
                OptionHint(
                    if (options.slipLane) "Add room to slow down or speed up where space allows."
                    else "Leave or join directly from the kerb lane.")
            }
        }
    }
}

@Composable
private fun OptionHint(text: String) = BasicText(text, style = caption.copy(color = ink.copy(alpha = 0.75f)))

// A switch with its name, as an iOS toggle row.
@Composable
private fun RoadToggle(title: String, on: Boolean, enabled: Boolean = true, change: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).alpha(if (enabled) 1f else 0.4f)
            .clickable(enabled, role = Role.Switch) { change(!on) }
            .semantics(mergeDescendants = true) { toggleableState = ToggleableState(on) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicText(title, Modifier.weight(1f), style = heading.copy(fontSize = 14.sp, fontWeight = FontWeight.Medium))
        Box(
            Modifier.size(51.dp, 31.dp).background(if (on) Color(0xFF34C759) else ink.copy(alpha = 0.16f), CircleShape)
                .padding(2.dp),
            contentAlignment = if (on) Alignment.CenterEnd else Alignment.CenterStart,
        ) {
            Box(Modifier.size(27.dp).background(Color.White, CircleShape))
        }
    }
}

// Text that stops growing before the largest system font sizes, as the
// bars do, so a title, a button or a choice still fits on its line.
@Composable
private fun Capped(content: @Composable () -> Unit) {
    val density = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(density.density, minOf(density.fontScale, 1.35f)), content = content)
}

// A row of choices, one of them chosen, as an iOS segmented picker.
@Composable
fun RoadSegments(titles: List<String>, chosen: Int, name: String, enabled: Boolean = true, choose: (Int) -> Unit) = Capped {
    Row(
        Modifier.fillMaxWidth().alpha(if (enabled) 1f else 0.4f)
            .background(ink.copy(alpha = 0.07f), RoundedCornerShape(10.dp)).padding(2.dp)
            .semantics { contentDescription = name },
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        for ((index, title) in titles.withIndex()) {
            val selected = index == chosen
            Box(
                Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
                    .background(if (selected) Color.White else Color.Transparent, segmentShape)
                    .clickable(enabled, role = Role.Tab) { choose(index) }
                    .semantics { this.selected = selected }
                    .padding(horizontal = 4.dp),
                contentAlignment = Alignment.Center,
            ) {
                // A long choice on a narrow phone shrinks to fit, as in
                // the iOS picker.
                BasicText(
                    title,
                    style = caption.copy(
                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium, textAlign = TextAlign.Center),
                    maxLines = 1,
                    autoSize = TextAutoSize.StepBased(minFontSize = 9.sp, maxFontSize = 13.sp))
            }
        }
    }
}

private val segmentShape = RoundedCornerShape(8.dp)

// The held radius, with minus and plus.
@Composable
private fun RadiusStepper(radius: Float, step: (Boolean) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        BasicText("${Math.round(radius)} m", Modifier.weight(1f), style = heading.copy(fontSize = 14.sp))
        Row(Modifier.background(ink.copy(alpha = 0.07f), RoundedCornerShape(10.dp))) {
            for ((up, label) in listOf(false to "−", true to "+")) {
                Box(
                    Modifier.size(46.dp, 44.dp).clickable(role = Role.Button) { step(up) }
                        .semantics { contentDescription = if (up) "Wider radius" else "Tighter radius" },
                    contentAlignment = Alignment.Center,
                ) {
                    BasicText(label, style = heading.copy(fontSize = 18.sp))
                }
            }
        }
    }
}
