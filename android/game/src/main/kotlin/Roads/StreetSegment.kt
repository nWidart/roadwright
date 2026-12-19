package com.playroadwright.game

import uniffi.roadwright_native.StreetPreview

// Where a street pin was, at one level.
data class RoadPin(val point: Point, val level: Int, val flipped: Boolean, val continuing: Boolean)

// Rust owns the edits. The street tool notes each street it builds in the
// session's history, so Undo and Redo can put its pin back.
class StreetSegment(val start: RoadPin, val end: RoadPin, val paired: Boolean) {
    companion object {
        fun of(draft: StreetPreview, start: Point, paired: Boolean, continuing: Boolean) = StreetSegment(
            RoadPin(start, draft.fromLevel, draft.flipped, continuing),
            RoadPin(draft.fingerEnd, draft.toLevel, draft.flipped && !draft.snapped, !draft.snapped),
            paired)
    }
}
