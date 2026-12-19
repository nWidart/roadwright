package com.playroadwright.game

// A tool the player opens from the bar: streets, buildings, junctions and
// so on. Each keeps its own state and works through the session, which
// it gets when it is made. A tool lives from the moment it opens until it
// closes. The session calls these on the main thread.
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
    // what a tool gave `Session.edited` for that edit, or null. It runs in
    // the queue, after the town changed.
    fun replayed(redo: Boolean, note: Any?) {}
}

// One line of words above the tool bar. A refused one shows in red.
data class Hint(val text: String, val refused: Boolean = false)
