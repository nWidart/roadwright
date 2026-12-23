package com.playroadwright.game.tools

import com.playroadwright.game.map.Stroke
import uniffi.roadwright_native.Status

// A tool the player opens from the bar: streets, buildings, junctions and
// so on. Each keeps its own state and works through the session, which
// it gets when it is made, from inside `session.enqueue`:
//
// - `session.ask` reads the town. It may change what Rust holds for a
//   preview or a selection, as `selectRoad` and `cancelStreet` do, but
//   never the town.
// - `session.commit(note, by = this)` changes the town with an edit that
//   Rust's Undo can take back, such as a street. `note` comes back in
//   `replayed`, also when the tool closed and opened again in between.
// - `session.change` changes the town with an edit that Rust's Undo
//   cannot take back, such as a bus stop. Undo and Redo go on past it.
//
// The town is saved after the action that changed it, so the tool can
// move its pin and play its sound first. A tool lives from the moment it
// opens until it closes. The session calls these on the main thread.
interface Tool {
    // A finger on the map, in metres. `ended` is true when it lifted. The
    // session has already counted the touch in `generation` and `gesture`,
    // so a tool notes them here and drops a late answer from Rust.
    fun touch(stroke: Stroke, ended: Boolean)

    // A tap on the map while the tool does not draw. The iOS bus tool
    // picks a stop or a line with it.
    fun tap(stroke: Stroke) {}

    // The finger left in a way that builds nothing: a second finger, a
    // lift over a bar, a new tool. Drop the preview, keep the rest.
    fun cancelTouch()

    // The same, told whether a second finger cancelled the stroke to move
    // the map. Only that keeps what the player chose for the next touch,
    // as the iOS layout tool keeps its angle. A tool that has nothing to
    // keep needs only `cancelTouch()`.
    fun cancelTouch(navigating: Boolean) = cancelTouch()

    // System Back or the Back of the bar. Undo one step of what the tool
    // holds, such as a pin, and answer true. Answer false when there is
    // nothing to undo, and the session closes the tool.
    fun back(): Boolean

    // Whether `back` would undo something, so the bar says Back, not Close.
    val canGoBack: Boolean

    // The line above the bar: a price, a refusal or how to use the tool.
    val hint: Hint?

    // Undo or Redo changed the town while this tool was open. `note` is
    // what a tool of this kind gave `Session.commit` for that edit. It is
    // null for an edit of another kind of tool, or one from before the
    // town was opened. It runs in the queue, after the town changed.
    fun replayed(redo: Boolean, note: Any?) {}

    // Undo or Redo was just queued while this tool was open. It runs on
    // the main thread, so what the tool queues here runs straight after
    // the town changes, before any other edit. A tool can turn `busy` on
    // until then, as the iOS junction panel does.
    fun replaying(redo: Boolean) {}

    // The town took steps while the tool was open, as the iOS bus manager
    // follows its arrivals. It runs in the queue before the new status
    // shows, so the tool can ask Rust about the same step. Unlike a
    // watcher, a tool may show what it read at once. It then shows for one
    // frame beside the old status, as the iOS bus tool does.
    suspend fun stepping(from: Status, to: Status) {}

    // Whether one finger on the map draws with the tool. When false it
    // moves the map and taps, as the iOS bus tool does while no line is
    // being edited. Call `session.toolChanged()` when it changes.
    val draws: Boolean get() = true

    // Whether the town must stand still while the tool is open, so the
    // clock stops. The iOS district planner stops it without drawing.
    // Call `session.toolChanged()` when it changes.
    val stopsClock: Boolean get() = draws

    // Whether Undo and Redo pause the town, as on the map. Behind the
    // junction panel it goes on, or its lights would stand still.
    val replayStopsClock: Boolean get() = true

    // Whether the map shows which way the lanes of highways go.
    val showsDirections: Boolean get() = true

    // Whether the tool is in the middle of an edit, as the iOS junction
    // and clipboard tools can be. Undo and Redo are off until it is not.
    // Keep it in Compose state, so the buttons follow it.
    val busy: Boolean get() = false
}

// One line of words above the tool bar. A refused one shows in red.
data class Hint(val text: String, val refused: Boolean = false)
