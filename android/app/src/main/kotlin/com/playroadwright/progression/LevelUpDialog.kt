package com.playroadwright.progression

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.buildings.FULL_ART
import com.playroadwright.buildings.LocalLots
import com.playroadwright.caption
import com.playroadwright.game.areas.planAreas
import com.playroadwright.game.progression.Progress
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.land.showLand
import com.playroadwright.paper
import com.playroadwright.shared.FoldDialog
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.windowHeight
import com.playroadwright.sun
import uniffi.roadwright_native.LevelUpWindow
import uniffi.roadwright_native.NewBuilding
import uniffi.roadwright_native.NextStep

// The window of a level just reached: what it paid, the ways on, the new
// buildings to place at once and everything it opened, as on the web.
// The clock waits while it shows. Back is the same as Continue. It shows only
// once, so a tap beside it does nothing.
@Composable
internal fun LevelUpDialog(progress: Progress, window: LevelUpWindow, sheets: Sheets, leaving: () -> Unit) {
    val session = progress.session
    DisposableEffect(session) {
        session.covered = true
        onDispose { session.covered = false }
    }
    // Close the window, then go where a button leads.
    fun leave(then: () -> Unit = {}) {
        progress.closeLevelUp()
        then()
    }
    FoldDialog({ leave() }, outsideCloses = false) {
        Column(
            Modifier.widthIn(max = 420.dp).heightIn(max = windowHeight() * 0.88f)
                .background(paper, RoundedCornerShape(24.dp))
                .semantics { paneTitle = "${window.kicker}. ${window.title}" }.padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Column(
                Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column {
                    BasicText(window.kicker, style = caption.copy(fontWeight = FontWeight.Bold))
                    BasicText(window.title, Modifier.semantics { heading() }, style = heading.copy(fontSize = 22.sp))
                }
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (window.money.isNotEmpty()) {
                        BasicText(
                            window.money,
                            Modifier.background(sun.copy(alpha = 0.45f), CircleShape)
                                .padding(horizontal = 14.dp, vertical = 8.dp),
                            style = heading)
                    }
                    if (window.expand.isNotEmpty()) Pill(window.expand, true) { leave { showLand(progress, sheets) } }
                    if (window.secondTown.isNotEmpty()) Pill(window.secondTown, false) { leave { session.planAreas() } }
                    Pill(window.goals, false) { leave { showGoals(progress, sheets, leaving) } }
                }
                if (window.buildings.isNotEmpty()) {
                    ReportHeader("Added to your building deck")
                    for (pair in window.buildings.chunked(2)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            for (building in pair) {
                                NewBuildingCard(building, Modifier.weight(1f)) {
                                    leave { session.map?.let { progress.guide(NextStep.Place(building.model), it) } }
                                }
                            }
                            if (pair.size == 1) Box(Modifier.weight(1f))
                        }
                    }
                }
                if (window.unlocks.isNotEmpty()) {
                    ReportHeader("Unlocked")
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        for (unlock in window.unlocks) {
                            if (window.pickTools) {
                                Pill(unlock.name, false) { leave { progress.use(unlock.tool) } }
                            } else {
                                BasicText(
                                    unlock.name,
                                    // Only named here, so not filled like a button.
                                    Modifier.border(1.dp, ink.copy(alpha = 0.2f), CircleShape)
                                        .padding(horizontal = 12.dp, vertical = 8.dp),
                                    style = reportBody)
                            }
                        }
                    }
                }
            }
            Box(Modifier.align(Alignment.End)) { ReportButton("Continue") { leave() } }
        }
    }
}

// A new building with how many there are and where it goes. A tap places it.
@Composable
private fun NewBuildingCard(building: NewBuilding, modifier: Modifier, place: () -> Unit) {
    val lots = LocalLots.current
    val roof = remember(building.model) { lots.roof(building.model.toInt(), FULL_ART)?.asImageBitmap() }
    val shape = RoundedCornerShape(15.dp)
    Column(
        modifier.background(Color.White, shape).border(1.dp, ink.copy(alpha = 0.2f), shape)
            .clickable(role = Role.Button, onClick = place).padding(10.dp).defaultMinSize(minHeight = 44.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        roof?.let { Image(it, null, Modifier.size(56.dp), contentScale = ContentScale.Fit) }
        BasicText(building.title, Modifier.fillMaxWidth(), style = heading)
        BasicText(building.hint, Modifier.fillMaxWidth(), style = caption)
    }
}
