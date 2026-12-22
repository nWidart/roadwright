import CoreGraphics

// A finger that rests on the map asks for a reading. It must never get in the
// way of a tap, a pan or a pinch, so only one finger that stays put can, and
// only a finger that did get a reading is no tap any more.
struct MapHold {
    // The same time as in the web game.
    static let delay = Duration.milliseconds(450)
    static let again = Duration.seconds(1)

    private var rest = IdleTap()
    private(set) var shown = false
    var point: CGPoint? { rest.origin }

    // `fingers` is how many are down now. A second one ends the hold for good.
    mutating func down(_ point: CGPoint, fingers: Int) {
        self = MapHold()
        if fingers == 1 { rest = IdleTap(point) }
    }

    // Whether the finger still rests. A small roll of the thumb is no move.
    mutating func rests(at point: CGPoint) -> Bool {
        if rest.accepts(point) { return true }
        shown = false
        return false
    }

    mutating func show() {
        if point != nil { shown = true }
    }

    mutating func end() { self = MapHold() }

    // The map moved under the finger. A reading it got still makes it no tap.
    mutating func lose() { rest = IdleTap() }
}
