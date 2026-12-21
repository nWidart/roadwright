package com.playroadwright.game.roads

import com.playroadwright.game.map.Point
import uniffi.roadwright_native.StreetPreview

// Where a street pin was, at one level.
data class RoadPin(val point: Point, val level: Int, val flipped: Boolean, val kind: Kind) {
    // A joined end still starts the next piece, but traffic can change
    // direction there.
    enum class Kind { START, OPEN, JOINED }
}

// Rust owns the edits. The street tool notes each street it builds in the
// session's history, so Undo and Redo can put its pin back. Other edits
// take a place in the same history but have no pin to restore.
class StreetSegment(val start: RoadPin, val end: RoadPin, val paired: Boolean) {
    companion object {
        fun of(draft: StreetPreview, start: Point, paired: Boolean, kind: RoadPin.Kind) = StreetSegment(
            RoadPin(start, draft.fromLevel, draft.flipped, kind),
            RoadPin(
                draft.fingerEnd, draft.toLevel, draft.flipped && !draft.snapped,
                if (draft.snapped) RoadPin.Kind.JOINED else RoadPin.Kind.OPEN),
            paired)
    }
}
