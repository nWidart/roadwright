package com.playroadwright

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.LayoutTool
import com.playroadwright.game.RampTool
import com.playroadwright.game.Session
import com.playroadwright.game.group
import com.playroadwright.game.previewJunction
import com.playroadwright.game.previewSlips
import com.playroadwright.game.reachedLayout
import com.playroadwright.game.turnShape
import uniffi.roadwright_native.JunctionView

// The Layouts tab of the junction panel: slips around a ring, or turn
// lanes and roundabouts for a street junction of three roads or more.
// Each card previews on the map in place of the panel and builds nothing
// until Build. Ported from the iOS JunctionPanel.
@Composable
internal fun JunctionLayouts(session: Session, junction: JunctionView) {
    val level = session.status?.level ?: 1u
    val words = heading.copy(textAlign = TextAlign.Center)
    if (junction.ring != null) {
        val slip = RampTool.slipRoad ?: return
        val locked = slip.level > level
        LayoutAction("Roundabout slips", Glyph.ROUNDABOUT_SLIPS, enabled = !locked) { session.previewSlips() }
        BasicText(
            if (locked) "Unlocks at level ${slip.level}." else "Preview right turns around a four-way ring.",
            Modifier.fillMaxWidth(), style = words)
    } else if (junction.motorway || junction.lanes.map { it.road }.toSet().size < 3) {
        BasicText(
            "Select a street junction with at least three roads to add turns or a roundabout.",
            Modifier.fillMaxWidth(), style = words)
    } else {
        LayoutTool.choices.firstOrNull { it.turn == junction.turnShape }?.let { turns ->
            val locked = !session.reachedLayout(turns)
            LayoutAction("Add turn lanes", Glyph.LAYOUT_TURN_LANES, enabled = !locked) { session.previewJunction(turns) }
            if (locked) BasicText("Unlocks at level ${turns.level}.", Modifier.fillMaxWidth(), style = words)
        }
        BasicText("Convert to roundabout", Modifier.fillMaxWidth(), style = heading.copy(fontSize = 17.sp))
        // Two columns at a large font, so no name breaks inside a word.
        val large = LocalDensity.current.fontScale > BAR_FONT_SCALE
        JunctionGrid(if (large) 150.dp else 98.dp, LayoutTool.choices.filter { it.group == 0 }, spacing = 9.dp) { choice ->
            LayoutChoiceCard(session, choice) { session.previewJunction(choice) }
        }
        BasicText(
            "Check the preview before building. Replaced roads may lose custom signs and lane connections.",
            Modifier.fillMaxWidth(), style = reportFootnote)
    }
}

// A wide card with a glyph and its name, dimmed while the town has not
// reached it.
@Composable
private fun LayoutAction(title: String, glyph: Glyph, enabled: Boolean, action: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 52.dp).catalogueCard(false)
            .clickable(enabled, role = Role.Button, onClick = action).alpha(if (enabled) 1f else 0.45f)
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(glyph, size = 20.dp)
        BasicText(title, style = heading)
    }
}
