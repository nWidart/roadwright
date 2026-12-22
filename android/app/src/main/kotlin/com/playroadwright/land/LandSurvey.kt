package com.playroadwright.land

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.caption
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.land.LandTile
import com.playroadwright.game.land.landSummary
import com.playroadwright.heading
import com.playroadwright.paper
import com.playroadwright.progression.Pill
import com.playroadwright.progression.ProgressGlyphs
import com.playroadwright.progression.ReportDisclosure
import com.playroadwright.progression.ReportHeader
import com.playroadwright.progression.ReportRow
import com.playroadwright.progression.reportBody
import com.playroadwright.progression.reportCard
import com.playroadwright.progression.sunCard
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import com.playroadwright.towns.danger
import uniffi.roadwright_native.LandScout
import uniffi.roadwright_native.LandSite

// The land of a numbered town, beside the grid: what the last action did,
// then the card of the scouted tile in the order of the web's
// app/src/progress/land.ts. A site leads to the map.
@Composable
internal fun LandSurvey(session: Session, map: MapPaths, missions: Boolean, secondTown: Boolean, modifier: Modifier) {
    val land = session.land
    val scout = land.scout
    Column(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(ProgressGlyphs.TILES, size = 18.dp)
            BasicText(map.landSummary, Modifier.weight(1f), style = heading)
            BasicText("${map.snapshot.unlocked.size / 2} owned", style = reportBody)
        }
        land.opened?.let { opened ->
            Row(
                Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                GlyphImage(ProgressGlyphs.DONE, size = 18.dp)
                ReportHeader("Tile ${opened.tile.coordinates} unlocked")
            }
            if (opened.swapped && session.canUndo) {
                Pill("Undo the exchange", primary = false, enabled = !land.busy, action = land::undoExchange)
            }
            if (secondTown && scout == null) BasicText(SECOND_TOWN, style = reportBody)
        }
        if (scout != null) {
            key(scout.x, scout.y) { ScoutCard(session, scout) }
        } else {
            land.guide?.let { site ->
                Column(Modifier.sunCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ReportHeader(site.model)
                    BasicText(site.hint, style = reportBody)
                    Pill("Show on the map", primary = true) { land.locate(site) }
                }
            }
            if (map.snapshot.unlockable.isNotEmpty()) {
                BasicText("Tap a + to scout the land next to your town.", style = reportBody)
            }
        }
        if (map.snapshot.tiles[5] < 1f && map.snapshot.unlockable.isNotEmpty()) {
            BasicText(
                if (missions) map.snapshot.landDebt.ifEmpty { NEXT_TOKEN } else NO_TOKENS, style = reportBody)
        }
    }
}

@Composable
private fun ScoutCard(session: Session, scout: LandScout) {
    val land = session.land
    val view = remember { BringIntoViewRequester() }
    LaunchedEffect(Unit) {
        // Once the sheet has made room for the card.
        withFrameNanos { }
        view.bringIntoView()
    }
    Column(
        Modifier.bringIntoViewRequester(view).reportCard(), verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        ReportHeader(scout.title)
        if (land.refusal.isNotEmpty()) {
            BasicText(
                land.refusal, Modifier.semantics { liveRegion = LiveRegionMode.Assertive },
                style = reportBody.copy(color = danger))
        }
        scout.relief?.let { relief ->
            Notice(relief.title, relief.text) { Pill(relief.button, primary = true, enabled = !land.busy) { land.advance(scout) } }
        }
        // An older map may offer one mine and no survey.
        if (scout.balance.isNotEmpty()) {
            ReportRow("Nearby terrain", scout.terrain, style = heading, valueStyle = reportBody)
            Column {
                ReportRow("Verified sites", scout.sitesNote, style = heading, valueStyle = reportBody)
                for (site in scout.sites) SiteRow(site) { land.locate(site) }
            }
            scout.warning?.let { warning ->
                Notice(warning.title, warning.text) {
                    Pill(warning.button, primary = true) { land.select(LandTile(warning.x, warning.y)) }
                }
            }
            if (scout.swaps.isNotEmpty()) {
                ReportDisclosure({ BasicText("Exchange an empty outer tile", this, style = heading) }) {
                    for (swap in scout.swaps) {
                        Pill(swap.label, primary = false, enabled = !land.busy) { land.exchange(scout, swap) }
                    }
                }
            }
            BasicText(scout.balance, style = reportBody)
            if (scout.unlock.isNotEmpty()) UnlockButton(scout.unlock, risky = scout.warning != null, !land.busy) { land.buy(scout) }
        }
    }
}

// A warning or an offer, with the button that answers it.
@Composable
private fun Notice(title: String, text: String, button: @Composable () -> Unit) {
    Column(Modifier.sunCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(ProgressGlyphs.WARNING, size = 18.dp)
            BasicText(title, style = heading)
        }
        BasicText(text, style = reportBody)
        button()
    }
}

// A place where a building fits. A tap shows it on the map.
@Composable
private fun SiteRow(site: LandSite, show: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
            .clickable(onClickLabel = "Show on the map", role = Role.Button, onClick = show),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(Glyph.SCOPE, size = 18.dp)
        ReportRow(site.model, site.note, Modifier.weight(1f))
        GlyphImage(ProgressGlyphs.FORWARD, size = 12.dp)
    }
}

// Red when Rust warned about the purchase.
@Composable
private fun UnlockButton(label: String, risky: Boolean, enabled: Boolean, unlock: () -> Unit) {
    Box(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
            .background(if (risky) danger.copy(alpha = 0.12f) else sun, if (risky) RoundedCornerShape(24.dp) else CircleShape)
            .clickable(enabled, role = Role.Button, onClick = unlock).padding(horizontal = 14.dp, vertical = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        BasicText(
            label,
            style = heading.copy(
                color = if (risky) danger else heading.color, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center))
    }
}

// The small name at the foot of a tile in the grid. TalkBack reads it with
// the tile.
@Composable
internal fun BoxScope.TileName(tile: LandTile, swaps: Boolean) = BarText {
    BasicText(
        "${tile.x}, ${tile.y}",
        Modifier.align(Alignment.BottomCenter).padding(bottom = 3.dp)
            .background(if (swaps) sun else paper.copy(alpha = 0.72f), RoundedCornerShape(6.dp))
            .padding(horizontal = 4.dp).clearAndSetSemantics { },
        style = caption.copy(fontSize = 10.sp, fontWeight = FontWeight.Bold), maxLines = 1)
}
