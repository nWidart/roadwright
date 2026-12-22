package com.playroadwright.game.buildings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.EditError
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import uniffi.roadwright_native.BuildingChoice
import uniffi.roadwright_native.BuildingSite
import uniffi.roadwright_native.BuildingTarget

// Place, move and remove buildings. Hold near a street to see the site,
// lift to place. Slide along a street to put up a row. Ported from the
// building parts of the iOS session.
class BuildingTool(private val session: Session, mode: Mode) : Tool {
    // What a finger on the map does.
    sealed interface Mode {
        data class Place(val model: UInt) : Mode
        data object Move : Mode
        data object Remove : Mode
    }

    var mode by mutableStateOf(mode)
        private set
    // The deck of the town, for the hint and the name in the bar.
    private val choices: List<BuildingChoice> get() = session.deck.choices
    // The building that Move or Remove works on.
    var selection by mutableStateOf<BuildingTarget?>(null)
        private set
    // Where the building under the finger would go, and what it would get.
    var site by mutableStateOf<BuildingSite?>(null)
        private set
    // The field of noise and air shows under the site, in place of the
    // rings of each source. Towns with the old rules have no field.
    var overField by mutableStateOf(false)
        private set
    // The row that goes up under the finger.
    var row by mutableStateOf<BuildingRow?>(null)
        private set
    // What the last row put up, until the next touch.
    var built by mutableStateOf<String?>(null)
        private set

    // Switch to another building, or to Move or Remove. Drop the selection.
    fun choose(next: Mode) {
        clearSelection()
        if (next == mode) return
        mode = next
        session.cue(Cue.CHOOSE)
    }

    override fun touch(stroke: Stroke, ended: Boolean) {
        // Clear the estimate with the finger, before the queued edit runs.
        if (ended) site = null
        built = null
        val current = mode
        if (current is Mode.Place && (row != null || stroke.slides)) {
            extend(current.model, stroke, ended)
            return
        }
        val request = session.generation
        session.enqueue {
            if (!ended && request != session.generation) return@enqueue
            val x = stroke.point.x.toFloat()
            val y = stroke.point.y.toFloat()
            // Read the selection here, so a quick tap after the one that
            // picked a building moves it.
            val selected = selection
            val (model, source) = when {
                current is Mode.Place -> current.model to null
                current == Mode.Move && selected != null -> selected.plot.model to selected
                else -> {
                    if (ended) select(x, y, current)
                    return@enqueue
                }
            }
            if (!ended) {
                val (preview, generated) = session.ask {
                    it.buildingSite(x, y, model, source, false) to it.generatedPlay()
                } ?: return@enqueue
                if (request == session.generation) {
                    site = preview
                    overField = generated
                }
                return@enqueue
            }
            // One call checks the site and builds, as on iOS. A site that
            // Rust refuses changes nothing, and says why in the bar.
            var result: BuildingSite? = null
            try {
                session.commit { game -> game.buildingSite(x, y, model, source, true).also { result = it }.allowed }
            } catch (refused: EditError) {
                if (request == session.generation) {
                    session.cue(Cue.REFUSED)
                    session.notice = result?.note ?: "Choose another spot"
                }
                return@enqueue
            }
            finish(Cue.PLACE)
        }
    }

    // Put up a building at every place the finger passed that has room.
    private fun extend(model: UInt, stroke: Stroke, ended: Boolean) {
        site = null
        // A row starts where the finger came down.
        val row = row ?: BuildingRow(model, stroke.origin).also { row = it }
        row.pass(stroke.point)
        session.enqueue {
            val places = row.take()
            if (places.isEmpty()) return@enqueue
            var words = ""
            var any = false
            // A place with no room is passed over without a word.
            val changed = session.extend { game ->
                for (place in places) {
                    val next = game.placeInRow(place.x.toFloat(), place.y.toFloat(), row.model) ?: continue
                    any = any || next.built
                    words = next.chips.joinToString(" · ")
                }
                any
            }
            row.words = words
            if (changed) session.cue(Cue.PLACE)
        }
        if (ended) endRow()
    }

    // What is up stays, and one Undo takes the whole row away again.
    private fun endRow() {
        if (row == null) return
        row = null
        val touched = session.generation
        session.enqueue {
            var words: String? = null
            val ended = session.extend(ends = true) { game ->
                words = game.endBuildingRow()
                words != null
            }
            if (ended && touched == session.generation) built = words
        }
    }

    // Move and Remove first pick the building under the finger.
    private suspend fun select(x: Float, y: Float, current: Mode) {
        val picked = session.ask { it.buildingTarget(x, y) }
        if (session.tool !== this || mode != current) return
        selection = picked
        session.cue(if (picked == null) Cue.REFUSED else Cue.CHOOSE)
        session.notice = if (picked == null) "Tap a building" else null
    }

    // Remove the selected building. It asks first: the bar shows the
    // building in red and says what removing it costs.
    fun removeSelected() {
        if (mode != Mode.Remove) return
        val selected = selection ?: return
        selection = null
        session.enqueue {
            session.removeBuilding(selected)
            selection = null
        }
    }

    private suspend fun finish(cue: Cue) {
        session.cue(cue)
        selection = null
        session.notice = null
    }

    override fun cancelTouch() {
        site = null
        built = null
        endRow()
        session.enqueue { session.ask { it.cancelStreet() } }
    }

    override val canGoBack: Boolean get() = selection != null
    override val showsDirections: Boolean get() = false

    // Back drops the selection.
    override fun back(): Boolean {
        if (selection == null) return false
        clearSelection()
        return true
    }

    private fun clearSelection() {
        session.cancelTouch()
        selection = null
        session.enqueue {
            selection = null
            session.notice = null
        }
    }

    // Undo and Redo may bring back or take away the building picked.
    override fun replayed(redo: Boolean, note: Any?) {
        selection = null
    }

    override val hint: Hint
        get() {
            site?.let { return Hint(it.note, refused = !it.allowed) }
            row?.let { if (it.words.isNotEmpty()) return Hint(it.words) }
            built?.let { return Hint(it) }
            session.notice?.let { return Hint(it, refused = true) }
            return Hint(
                when (val current = mode) {
                    is Mode.Place -> {
                        val choice = choices.getOrNull(current.model.toInt())
                        when {
                            choice?.remaining == 0u -> "None left · Choose another building"
                            choice != null && choice.remaining == null -> "Unlimited · $AIM"
                            else -> AIM
                        }
                    }
                    Mode.Move -> if (selection == null) "Tap a building to move" else "Choose a new spot beside a road"
                    Mode.Remove -> selection?.let(session.deck::removalHint)
                        ?: "Tap a building to inspect it before removal"
                })
        }

    // The name in the bar: the model and how many cards are left, or the
    // action.
    val name: String
        get() = when (val current = mode) {
            is Mode.Place -> choices.getOrNull(current.model.toInt())?.let { choice ->
                choice.shortName + (choice.remaining?.let { " ×$it" } ?: "")
            } ?: "Buildings"
            Mode.Move -> "Move"
            Mode.Remove -> "Remove"
        }

    private companion object {
        const val AIM = "Hold to aim one · Slide along a road for a row"
    }
}

// Remove a building, as the building tool and the bulldozer do. It is free.
internal suspend fun Session.removeBuilding(target: BuildingTarget) {
    commit { it.removeBuilding(target) }
    cue(Cue.DEMOLISH)
    notice = null
}

// Open the building tool in this mode, or switch the open one to it.
fun Session.buildings(mode: BuildingTool.Mode) {
    (tool as? BuildingTool)?.choose(mode) ?: open(BuildingTool(this, mode))
}
