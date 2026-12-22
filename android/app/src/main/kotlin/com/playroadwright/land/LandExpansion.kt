package com.playroadwright.land

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.playroadwright.game.MapPaths
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.land.LandTile
import com.playroadwright.game.land.landSummary
import com.playroadwright.game.land.roomForSecondTown
import com.playroadwright.game.land.tileRadius
import com.playroadwright.game.land.tileTokens
import com.playroadwright.game.land.townPinCount
import com.playroadwright.game.progression.Progress
import com.playroadwright.heading
import com.playroadwright.progression.ProgressGlyphs
import com.playroadwright.progression.ReportHeader
import com.playroadwright.progression.ReportSheet
import com.playroadwright.progression.reportBody
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.windowHeight
import com.playroadwright.sun
import kotlinx.coroutines.launch

// Open the map tiles, also from the window of a level that gave a token.
fun showLand(progress: Progress, sheets: Sheets) = sheets.show("Map tiles") { LandExpansion(progress, progress.missions, sheets::close) }

// Spend tile tokens on land next to the town. `done` closes the page:
// back to the overview when it opened from there. Ported from the iOS
// LandExpansion.
@Composable
internal fun LandExpansion(progress: Progress, missions: Boolean, done: () -> Unit) {
    val session = progress.session
    val map = session.map ?: return
    // The progress keeps `unlocking`, so a turn of the phone keeps it too.
    val unlocking = progress.unlocking
    BackHandler { if (!unlocking) done() }
    // The chosen and the last unlocked tile outlast a turn of the phone.
    var selection by rememberSaveable(stateSaver = tileSaver) { mutableStateOf(null) }
    var opened by rememberSaveable(stateSaver = tileSaver) { mutableStateOf(null) }
    // The status changes with every step. Ask only whether the answer did.
    val pins = remember(map) { map.townPinCount }
    val secondTown by remember(pins) { derivedStateOf { session.status?.roomForSecondTown(pins) == true } }
    val scope = rememberCoroutineScope()
    val compact = windowHeight() < 480.dp
    val choose = { tile: LandTile? ->
        selection = tile
        if (tile != null) session.cue(Cue.CHOOSE)
    }
    val unlock = { tile: LandTile ->
        progress.unlockTile(tile.x, tile.y, map)
        scope.launch {
            session.waitForInput()
            selection = null
            val current = session.map
            if (session.error != null) {
                done()
            } else if (current != null && tile in LandTile.tiles(current.snapshot.unlocked)) {
                opened = tile
            }
        }
        Unit
    }
    ReportSheet("Map tiles", "Done", { if (!unlocking) done() }) {
        if (compact) {
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                LandGrid(map, selection, !unlocking, choose, Modifier.width(260.dp))
                Details(map, missions, secondTown, selection, opened, unlocking, unlock, Modifier.weight(1f))
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(18.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                LandGrid(map, selection, !unlocking, choose, Modifier.widthIn(max = 480.dp).fillMaxWidth())
                Details(
                    map, missions, secondTown, selection, opened, unlocking, unlock,
                    Modifier.widthIn(max = 480.dp).fillMaxWidth())
            }
        }
    }
}

// Keeps a tile as its two numbers.
private val tileSaver = Saver<LandTile?, IntArray>(
    save = { tile -> tile?.let { intArrayOf(it.x, it.y) } },
    restore = { LandTile(it[0], it[1]) },
)

@Composable
private fun Details(
    map: MapPaths,
    missions: Boolean,
    secondTown: Boolean,
    selection: LandTile?,
    opened: LandTile?,
    unlocking: Boolean,
    unlock: (LandTile) -> Unit,
    modifier: Modifier,
) {
    val radius = map.tileRadius
    Column(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphImage(ProgressGlyphs.TILES, size = 18.dp)
            BasicText(map.landSummary, Modifier.weight(1f), style = heading)
            BasicText("${map.snapshot.unlocked.size / 2} owned", style = reportBody)
        }
        if (opened != null && selection == null) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                GlyphImage(ProgressGlyphs.DONE, size = 18.dp)
                ReportHeader("Tile ${opened.name(radius)} unlocked")
            }
            if (secondTown) {
                BasicText(
                    "Room for a second town. Open Towns & districts to plan a road link and compare jobs and visits.",
                    style = reportBody)
            }
        }
        if (map.snapshot.unlockable.isNotEmpty()) {
            when {
                map.tileTokens == 0 -> BasicText(
                    if (missions) "Reach the next city level to earn a tile token."
                    else "This town has missions turned off and cannot earn more tokens.",
                    style = reportBody)
                selection != null -> {
                    BasicText("Unlocking land is permanent.", style = reportBody)
                    Box(
                        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).background(sun, CircleShape)
                            .clickable(!unlocking, role = Role.Button) { unlock(selection) },
                        contentAlignment = Alignment.Center,
                    ) {
                        BasicText("Unlock ${selection.name(radius)} · 1 token", style = heading)
                    }
                }
                else -> BasicText("Tap a + to choose land next to your town.", style = reportBody)
            }
        }
    }
}
