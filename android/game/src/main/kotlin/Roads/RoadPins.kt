package com.playroadwright.game

import uniffi.roadwright_native.StreetPreview

// Rust owns the edits. Only the street pin is local to this drawing session.
// Other edits take a place in the same history but have no pin to restore.
class RoadPins {
    data class Pin(val point: Point, val level: Int, val flipped: Boolean, val continuing: Boolean)

    class Segment(val start: Pin, val end: Pin, val paired: Boolean)

    private val done = mutableListOf<Segment?>()
    private val undone = mutableListOf<Segment?>()

    fun record(draft: StreetPreview, start: Point, paired: Boolean, continuing: Boolean): Pin {
        val before = Pin(start, draft.fromLevel, draft.flipped, continuing)
        val after = Pin(draft.fingerEnd, draft.toLevel, draft.flipped && !draft.snapped, !draft.snapped)
        record(Segment(before, after, paired))
        return after
    }

    fun record(segment: Segment? = null) {
        done += segment
        undone.clear()
    }

    fun replay(redo: Boolean, paired: Boolean): Pin? {
        // An edit with no pin is a null entry, so test for an empty list.
        val segment = if (redo) {
            if (undone.isEmpty()) return null
            undone.removeAt(undone.lastIndex).also { done += it }
        } else {
            if (done.isEmpty()) return null
            done.removeAt(done.lastIndex).also { undone += it }
        }
        if (segment == null || segment.paired != paired) return null
        return if (redo) segment.end else segment.start
    }
}
