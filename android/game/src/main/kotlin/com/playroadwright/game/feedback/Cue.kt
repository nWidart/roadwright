package com.playroadwright.game.feedback

// Something the player did that the game answered, for sound and touch
// feedback to follow. The names are those of the iOS game. The session
// only reports them, through `Session.cue`. It never plays anything.
enum class Cue {
    TOOL, CHOOSE, TICK, ROAD_START, ROAD_BUILT, REFUSED, UPGRADE, PLACE, DEMOLISH,
    SIGN, LOOK, CLOSE, PAUSE, UNDO, GROW, UNLOCK, LETTER, THANKS,
}
