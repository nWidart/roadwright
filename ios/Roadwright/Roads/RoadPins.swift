import CoreGraphics

// Rust owns the edits. Only the street pin is local to this drawing session.
// Other edits take a place in the same history but have no pin to restore.
struct RoadPins {
    // A joined end still starts the next piece, but traffic can change direction there.
    enum Kind { case start, open, joined }

    struct Pin {
        let point: CGPoint
        let level: Int32
        let flipped: Bool
        let kind: Kind
    }

    struct Segment {
        let start: Pin
        let end: Pin
        let paired: Bool
    }

    private var done: [Segment?] = []
    private var undone: [Segment?] = []

    mutating func record(_ draft: StreetPreview, start: CGPoint, paired: Bool, kind: Kind) -> Pin {
        let before = Pin(point: start, level: draft.fromLevel, flipped: draft.flipped, kind: kind)
        let after = Pin(point: draft.fingerEnd, level: draft.toLevel,
                        flipped: draft.flipped && !draft.snapped, kind: draft.snapped ? .joined : .open)
        record(Segment(start: before, end: after, paired: paired))
        return after
    }

    mutating func record(_ segment: Segment? = nil) {
        done.append(segment)
        undone.removeAll()
    }

    mutating func replay(redo: Bool, paired: Bool) -> Pin? {
        let segment: Segment?
        if redo {
            guard let next = undone.popLast() else { return nil }
            done.append(next)
            segment = next
        } else {
            guard let last = done.popLast() else { return nil }
            undone.append(last)
            segment = last
        }
        guard let segment, segment.paired == paired else { return nil }
        return redo ? segment.end : segment.start
    }
}
