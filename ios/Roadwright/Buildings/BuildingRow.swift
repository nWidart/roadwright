import CoreGraphics

// Buildings going up along a road under one slide of the finger. A finger
// that rests first aims one building instead, which goes up when it lifts.
// Work that still waits for Rust holds on to its own row, so a quick next row
// can not take its places.
final class RowDraft {
    // Places the finger passed that Rust has not tried yet.
    var path: [CGPoint]
    // The name, then how many are up.
    var chips: [String] = []

    var words: String { chips.joined(separator: " · ") }

    init(from point: CGPoint) { path = [point] }

    // Every place counts, also those that came while Rust was busy.
    func take() -> [CGPoint] {
        defer { path = [] }
        return path
    }
}

extension Stroke {
    var slides: Bool { dragged && !placingPin }
}
