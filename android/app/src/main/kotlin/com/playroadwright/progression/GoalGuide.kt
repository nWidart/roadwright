package com.playroadwright.progression

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.game.MapPaths
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.streetSketch
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.windowHeight
import com.playroadwright.shared.windowWidth
import com.playroadwright.sun
import kotlinx.coroutines.launch
import uniffi.roadwright_native.GuideAction
import uniffi.roadwright_native.GuideItem
import uniffi.roadwright_native.GuideStep

// The next step of a made-up town at levels 1 to 3: the guided card of the
// web game. It shows under the level button, and whole in the goals.

// Take the step of a button and go to the map. Review traffic opens the
// overview instead, while a queue stands out. `leaving` is as in
// `showOverview`, and `leave` also closes the sheet that shows the button.
internal suspend fun takeGoalStep(
    progress: Progress, sheets: Sheets, step: GuideStep, survey: MapPaths, compact: Boolean,
    leaving: () -> Unit = {}, leave: () -> Unit = {},
) {
    if (step == GuideStep.ReviewTraffic && progress.queueAdvice() != null) {
        showOverview(progress, sheets, trafficFirst = true, leaving = leaving)
    } else if (progress.take(step, survey, compact)) {
        leave()
    }
}

// The guide over the map, folded or open. It leaves out the stops of a
// journey, as the web's folded card does. It hides with the level button,
// and under the key of a map layer, which needs its room. While the sketch
// of a street shows it stays with the street tool open, to hide the sketch.
@Composable
fun GoalGuideCard(progress: Progress, sheets: Sheets, modifier: Modifier = Modifier) {
    val session = progress.session
    val sketch = session.streetSketch
    // The card hides as soon as a step opens something. The step goes on.
    val scope = rememberCoroutineScope()
    val level by remember(progress) { derivedStateOf { progress.visibleLevel } }
    val drawing = sketch.street != null && session.tool is StreetTool
    val guide = progress.goals?.card?.guide.orEmpty()
    val short = windowHeight() < 480.dp
    if (guide.isEmpty() || !levelHints().shown || progress.layers.overlay != null) return
    if (level == null && !drawing) return
    // A phone on its side has room for a banner or for this.
    if (short && (progress.visibleDay != null || progress.visibleCommutes != null)) return
    val folded = progress.guideFolded
    val shape = RoundedCornerShape(18.dp)
    Row(
        modifier.widthIn(max = 320.dp).shadow(4.dp, shape, ambientColor = ink, spotColor = ink).background(paper, shape)
            .padding(start = 12.dp),
        verticalAlignment = Alignment.Top,
    ) {
        if (folded) {
            BasicText("Next step", Modifier.align(Alignment.CenterVertically), style = heading)
        } else {
            Column(
                Modifier.weight(1f, fill = false).heightIn(max = windowHeight() * if (short) 0.42f else 0.36f)
                    .verticalScroll(rememberScrollState()).padding(vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                GuideItems(progress, guide, stops = false) { step ->
                    val map = session.map ?: return@GuideItems
                    scope.launch { takeGoalStep(progress, sheets, step, map, short) }
                }
            }
        }
        val label = if (folded) "Show the next step" else "Fold the next step"
        Box(
            Modifier.size(44.dp).clickable(role = Role.Button) { progress.foldGuide(!folded) }
                .semantics { contentDescription = label },
            contentAlignment = Alignment.Center,
        ) {
            GlyphImage(if (folded) ProgressGlyphs.PLUS else ProgressGlyphs.MINUS, size = 16.dp)
        }
    }
}

// The lines and the buttons of the guide, in the order of the web.
// `leave` runs when a sketch of a street needs the map.
@Composable
internal fun GuideItems(
    progress: Progress, guide: List<GuideItem>, stops: Boolean, leave: () -> Unit = {}, take: (GuideStep) -> Unit,
) {
    val sketch = progress.session.streetSketch
    val shown = sketch.street
    val joined = guide.firstNotNullOfOrNull { (it as? GuideItem.Preview)?.joined }?.takeIf { shown != null }
    for (item in guide) when (item) {
        is GuideItem.Heading -> BasicText(item.text, style = heading)
        is GuideItem.Text -> BasicText(item.text, style = reportBody)
        is GuideItem.Stops -> if (stops) FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for (stop in item.stops) GuideButton(stop, take)
        }
        is GuideItem.Buttons -> when {
            // The street tool is in the hand already.
            joined != null && progress.session.tool != null -> BasicText(joined, style = heading)
            joined != null -> GuideButton(item.buttons[0].copy(label = joined), take)
            // Few short buttons share a line. The shops of level 3 do not.
            else -> FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                for (button in item.buttons) GuideButton(button, take)
            }
        }
        is GuideItem.Preview ->
            if (sketch.missing) {
                BasicText(item.missing, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = reportBody)
            } else {
                val width = windowWidth().value.toDouble()
                val height = windowHeight().value.toDouble()
                Pill(shown?.label ?: item.label, primary = false) {
                    sketch.toggle(width, height)
                    leave()
                }
            }
    }
}

@Composable
private fun GuideButton(action: GuideAction, take: (GuideStep) -> Unit) =
    Pill(action.label, action.primary) { take(action.step) }

// A button that wraps its words when they do not fit on a line.
@Composable
internal fun Pill(label: String, primary: Boolean, modifier: Modifier = Modifier, action: () -> Unit) {
    BasicText(
        label,
        modifier.defaultMinSize(minHeight = 44.dp)
            .background(if (primary) sun else ink.copy(alpha = 0.08f), RoundedCornerShape(22.dp))
            .clickable(role = Role.Button, onClick = action).padding(horizontal = 14.dp, vertical = 12.dp),
        style = heading.copy(fontWeight = if (primary) FontWeight.Bold else FontWeight.Medium))
}
