import CoreGraphics

// Rust owns the edits. Only the street pin is local to this drawing session.
// Other edits take a place in the same history but have no pin to restore.
struct RoadPins {
    struct Segment {
        let start: CGPoint
        let end: CGPoint
        let paired: Bool
    }

    private var done: [Segment?] = []
    private var undone: [Segment?] = []

    mutating func record(_ segment: Segment? = nil) {
        done.append(segment)
        undone.removeAll()
    }

    mutating func replay(redo: Bool, paired: Bool) -> CGPoint? {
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
