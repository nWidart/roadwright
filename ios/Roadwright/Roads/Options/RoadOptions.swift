import Foundation

// The finger chooses the next level. Moving it never changes the pinned end.
struct RoadOptions {
    var startLevel: Int32 = 0
    var level: Int32 = 0
    var assisted = true
    var smoothTaps = true
    var shortTurn = false
    var holding = false
    var radius: Float = 30
    var flipped = false
    var slipLane = true
    var busLanes: UInt8 = 0
    var pinKind: RoadPins.Kind = .start
    var continuing: Bool { pinKind != .start }

    var settings: StreetOptions {
        StreetOptions(level: level, assisted: assisted, shortTurn: shortTurn,
                      radius: holding && assisted ? radius : nil, flipped: flipped, slipLane: slipLane,
                      busLanes: busLanes)
    }

    mutating func pin(_ level: Int32, kind: RoadPins.Kind = .start) {
        startLevel = level
        self.level = level
        pinKind = kind
    }

    mutating func restore(_ pin: RoadPins.Pin, oneWay: Bool) {
        self.pin(pin.level, kind: pin.kind)
        flipped = oneWay && pin.flipped
    }

    mutating func stop() {
        flipped = false
        pinKind = .start
        startLevel = level
    }

    func shape(_ stroke: Stroke, from start: CGPoint) -> StreetShape {
        let hold = holding && assisted
        if !stroke.dragged {
            if shortTurn || hold { return .follow }
            return smoothTaps ? .automatic : .straight
        }
        return stroke.shape(from: start, holdRadius: hold)
    }

    static func name(_ level: Int32) -> String {
        level == 0 ? "Ground" : "Level \(level)"
    }
}

extension RoadChoice {
    var maxBusLanes: UInt8 {
        if forward < 2 || group == 2 { return 0 }
        return backward >= 2 ? 2 : 1
    }
}

extension Session {
    // A direct drag has no persistent pin until release.
    var drawingStart: CGPoint? {
        if let start { return start }
        guard let preview, preview.line.count >= 4 else { return nil }
        return preview.line.point(preview.flipped ? preview.line.count - 2 : 0)
    }

    var streetHint: String {
        if let target {
            return target.allowed && !target.snapped && !target.guides.isEmpty ? "Aligned" : target.note
        }
        if options.continuing { return "Continue from + or choose New street" }
        if paired { return "Tap the centre of the divided highway" }
        if options.flipped { return "Traffic runs back towards the start" }
        if road.backward == 0 { return "Draw in the direction of traffic" }
        if road.group == 2 { return "Tap the start · Drag to bend" }
        return "Drag to build or tap both ends · Hold to aim"
    }

    var canElevate: Bool { (status?.level ?? 0) >= elevationLevel() }
    var singleOneWay: Bool { road.backward == 0 && !paired }
}

extension StreetPreview {
    var onGuide: Bool { allowed && (snapped || !guides.isEmpty) }
    var fingerEnd: CGPoint { line.point(flipped ? 0 : line.count - 2) }

    // As the web says it, with the levels, the price and how to fix a refusal.
    var summary: String { finished?.words ?? note }
}
