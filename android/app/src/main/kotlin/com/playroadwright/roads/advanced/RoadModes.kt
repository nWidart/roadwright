package com.playroadwright.roads.advanced

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.playroadwright.game.Session
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.advanced.RoadEditMemory
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.game.roads.advanced.RoadModeTool
import com.playroadwright.game.roads.advanced.editRoads
import com.playroadwright.game.roads.advanced.reshapeRoad
import com.playroadwright.game.roads.advanced.roadEdits
import com.playroadwright.roads.RoadSegments
import com.playroadwright.shared.windowHeight
import uniffi.roadwright_native.RoadChoice

// What the road tabs of the catalogue do with a card: draw the road,
// upgrade to it, lay out a grid of it or build it beside another, with
// the spacing or block size chosen above the cards. Ported from the iOS
// road catalogue's mode picker.
class RoadModeChoice(mode: RoadEditMode, spacing: Int, block: Int) {
    var mode by mutableStateOf(mode)
    var spacing by mutableIntStateOf(spacing)
    var block by mutableIntStateOf(block)

    // A divided highway builds both ways only when drawn.
    fun paired(road: RoadChoice, bothWays: Boolean) = mode == RoadEditMode.DRAW && road.divided && bothWays

    fun pick(session: Session, road: RoadChoice, paired: Boolean) = session.editRoads(mode, road, block, spacing, paired)

    // The card of the road the open tool works with, in this mode.
    fun selected(session: Session, road: RoadChoice, paired: Boolean): Boolean = when (val open = session.tool) {
        is StreetTool -> mode == RoadEditMode.DRAW && open.road == road && open.paired == paired
        is RoadModeTool -> open.mode == mode && open.road == road && !paired
        else -> false
    }

    companion object {
        // The modes the road tabs offer. Reshape needs no card: it goes
        // straight back to the map.
        val modes = listOf(
            RoadEditMode.DRAW, RoadEditMode.UPGRADE, RoadEditMode.RESHAPE, RoadEditMode.GRID, RoadEditMode.PARALLEL)
    }
}

// The choice opens on the mode of the road tool that is open, and on the
// spacing and block size the session used last. It lasts through a turn
// of the phone.
@Composable
fun rememberRoadModeChoice(session: Session): RoadModeChoice = rememberSaveable(saver = roadModeSaver) {
    val memory = session.roadEdits
    val open = (session.tool as? RoadModeTool)?.mode?.takeIf { it in RoadModeChoice.modes && it != RoadEditMode.RESHAPE }
    RoadModeChoice(open ?: RoadEditMode.DRAW, memory.parallelSpacing, memory.blockSize)
}

private val roadModeSaver = listSaver<RoadModeChoice, Int>(
    save = { listOf(it.mode.ordinal, it.spacing, it.block) },
    restore = { RoadModeChoice(RoadEditMode.entries[it[0]], it[1], it[2]) },
)

// The modes, then the spacing of a parallel road, the size of a grid
// block or, for Draw, `extra`. A phone on its side shows them in one row.
@Composable
fun RoadModePicker(session: Session, choice: RoadModeChoice, close: () -> Unit, extra: @Composable () -> Unit) {
    val modes = RoadModeChoice.modes
    @Composable
    fun Modes() = RoadSegments(modes.map { it.title }, modes.indexOf(choice.mode), "Road tool") { index ->
        val mode = modes[index]
        if (mode == RoadEditMode.RESHAPE) {
            // Reshape any road, with the road last picked.
            session.editRoads(RoadEditMode.RESHAPE, session.reshapeRoad())
            close()
        } else {
            choice.mode = mode
        }
    }

    @Composable
    fun Details() = when (choice.mode) {
        RoadEditMode.PARALLEL -> {
            val spacings = RoadEditMemory.spacings
            RoadSegments(spacings.map { "$it m" }, spacings.indexOf(choice.spacing), "Spacing") {
                choice.spacing = spacings[it]
            }
        }
        RoadEditMode.GRID -> {
            val blocks = RoadEditMemory.blocks
            RoadSegments(blocks.map { "$it m" }, blocks.indexOf(choice.block), "Block width") {
                choice.block = blocks[it]
            }
        }
        // Only Draw builds a divided highway both ways.
        RoadEditMode.DRAW -> extra()
        else -> {}
    }
    if (windowHeight() < 480.dp) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1.4f)) { Modes() }
            Box(Modifier.weight(1f)) { Details() }
        }
    } else {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Modes()
            Details()
        }
    }
}
