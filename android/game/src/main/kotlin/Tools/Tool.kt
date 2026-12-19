package com.playroadwright.game

// A tool the player opens from the bar: streets, buildings, junctions and
// so on. Each keeps its own state and works through the session, which
// it gets when it is made: `session.ask` to read the town and
// `session.commit` to change it. A tool lives from the moment it opens
// until it closes. The session calls these on the main thread.
interface Tool {
    // A finger on the map, in metres. `ended` is true when it lifted. The
    // session has already counted the touch in `generation` and `gesture`,
    // so a tool notes them here and drops a late answer from Rust.
    fun touch(stroke: Stroke, ended: Boolean)

    // The finger left in a way that builds nothing: a second finger, a
    // lift over a bar, a new tool. Drop the preview, keep the rest.
    fun cancelTouch()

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

    // Whether one finger on the map draws with the tool. When false it
    // moves the map and taps, as the iOS bus tool does while no line is
    // being edited. Call `session.toolChanged()` when it changes.
    val draws: Boolean get() = true

    // Whether the town must stand still while the tool is open, so the
    // clock stops. The iOS district planner stops it without drawing.
    // Call `session.toolChanged()` when it changes.
    val stopsClock: Boolean get() = draws

    // Whether the tool is in the middle of an edit, as the iOS junction
    // and clipboard tools can be. Undo and Redo wait until it is not.
    val busy: Boolean get() = false
}

// One line of words above the tool bar. A refused one shows in red.
data class Hint(val text: String, val refused: Boolean = false)
