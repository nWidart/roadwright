package com.playroadwright.game

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.roadwright_native.BuildingChoice
import uniffi.roadwright_native.BuildingSite
import uniffi.roadwright_native.BuildingTarget

// Place, move and remove buildings. Hold near a street to see the site,
// lift to place. Ported from the building parts of the iOS session.
class BuildingTool(private val session: Session, mode: Mode) : Tool {
    // What a finger on the map does.
    sealed interface Mode {
        data class Place(val model: UInt) : Mode
        data object Move : Mode
        data object Remove : Mode
    }

    var mode by mutableStateOf(mode)
        private set
    // The catalogue of the town, for the hint and the name in the bar.
    var choices by mutableStateOf(emptyList<BuildingChoice>())
        private set
    // The building that Move or Remove works on.
    var selection by mutableStateOf<BuildingTarget?>(null)
        private set
    // Where the building under the finger would go, and what it would get.
    var site by mutableStateOf<BuildingSite?>(null)
        private set
    // The tab of the catalogue the player saw last, while the tool is open.
    var category by mutableIntStateOf(0)

    init {
        refresh()
    }

    // Switch to another building, or to Move or Remove. Drop the selection.
    fun choose(next: Mode) {
        clearSelection()
        if (next == mode) return
        mode = next
        session.cue(Cue.CHOOSE)
    }

    private fun refresh() = session.enqueue { choices = session.catalogue() }

    override fun touch(stroke: Stroke, ended: Boolean) {
        // Clear the estimate with the finger, before the queued edit runs.
        if (ended) site = null
        val request = session.generation
        val current = mode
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
                val preview = session.ask { it.buildingSite(x, y, model, source, false) }
                if (request == session.generation) site = preview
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
            session.commit { it.removeBuilding(selected) }
            finish(Cue.DEMOLISH)
        }
    }

    private suspend fun finish(cue: Cue) {
        session.cue(cue)
        choices = session.catalogue()
        selection = null
        session.notice = null
    }

    override fun cancelTouch() {
        site = null
        session.enqueue { session.ask { it.cancelStreet() } }
    }

    override val canGoBack: Boolean get() = selection != null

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

    // Undo and Redo may bring back or take away a building, and a card.
    override fun replayed(redo: Boolean, note: Any?) {
        selection = null
        refresh()
    }

    override val hint: Hint
        get() {
            site?.let { return Hint(it.note, refused = !it.allowed) }
            session.notice?.let { return Hint(it, refused = true) }
            return Hint(
                when (val current = mode) {
                    is Mode.Place -> {
                        val choice = choices.getOrNull(current.model.toInt())
                        when {
                            choice?.remaining == 0u -> "None left · Choose another building"
                            choice != null && choice.remaining == null -> "Unlimited · Hold to preview · Lift to place"
                            else -> "Hold to preview · Release beside a road"
                        }
                    }
                    Mode.Move -> if (selection == null) "Tap a building to move" else "Choose a new spot beside a road"
                    Mode.Remove -> selection?.let(::removalHint) ?: "Tap a building to inspect it before removal"
                })
        }

    private fun removalHint(selected: BuildingTarget): String {
        val choice = choices.getOrNull(selected.plot.model.toInt())
        val consequence = if (choice?.kind == 0u) "Residents will leave town." else "Workers will lose their jobs."
        return "Remove ${choice?.name?.lowercase() ?: "this building"}? Free. $consequence"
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
}

// Open the building tool in this mode, or switch the open one to it.
fun Session.buildings(mode: BuildingTool.Mode) {
    (tool as? BuildingTool)?.choose(mode) ?: open(BuildingTool(this, mode))
}
