import CoreGraphics

// A mark on the map that VoiceOver can find. The map itself is a picture, so
// MapBubbles reads these out.
struct MapMark: Equatable {
    let label: String
    let at: CGPoint
}
