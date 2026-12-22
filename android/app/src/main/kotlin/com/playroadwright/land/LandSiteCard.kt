package com.playroadwright.land

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.playroadwright.PlayModel
import com.playroadwright.caption
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.progression.Pill
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.windowHeight

// What to do with the site that the map shows, and the way back to the
// tile it was found on. It hides while anything else is open. The mark
// stays for the street tool.
@Composable
fun LandSiteCard(model: PlayModel, modifier: Modifier = Modifier) {
    val session = model.session
    val progress = model.progress
    val land = session.land
    val site = land.site ?: return
    if (session.tool != null || session.loading || model.sheets.shown != null || model.menu || model.inspection.showing) return
    // A phone on its side has room for a banner or for this.
    if (windowHeight() < 480.dp && (progress.visibleDay != null || progress.visibleCommutes != null)) return
    val shape = RoundedCornerShape(18.dp)
    Row(
        modifier.widthIn(max = 340.dp).shadow(4.dp, shape, ambientColor = ink, spotColor = ink).background(paper, shape)
            .padding(start = 14.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Column(Modifier.weight(1f, fill = false).padding(vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
                BasicText(site.model, style = heading)
                BasicText(site.hint, style = caption)
            }
            Pill(land.scout?.let { "Back to ${it.title.lowercase()}" } ?: "Map tiles", primary = false) {
                showLand(progress, model.sheets)
            }
        }
        Box(
            Modifier.size(44.dp).clickable(role = Role.Button) { land.hideSite() }
                .semantics { contentDescription = "Hide the site" },
            contentAlignment = Alignment.Center,
        ) {
            GlyphImage(Glyph.CLOSE, size = 14.dp)
        }
    }
}
