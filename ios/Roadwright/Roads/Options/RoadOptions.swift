import Foundation

// The finger chooses the next level. Moving it never changes the pinned end.
struct RoadOptions {
    var startLevel: Int32 = 0
    var level: Int32 = 0
    var assisted = true
    var shortTurn = false
    var holding = false
    var radius: Float = 30
    var flipped = false
    var slipLane = true
    var busLanes: UInt8 = 0
    var continuing = false

    var settings: StreetOptions {
        StreetOptions(level: level, assisted: assisted, shortTurn: shortTurn,
                      radius: holding && assisted ? radius : nil, flipped: flipped, slipLane: slipLane,
                      busLanes: busLanes)
    }

    mutating func pin(_ level: Int32, continuing: Bool = false) {
        startLevel = level
        self.level = level
        self.continuing = continuing
    }

    mutating func restore(_ pin: RoadPins.Pin, oneWay: Bool) {
        self.pin(pin.level, continuing: pin.continuing)
        flipped = oneWay && pin.flipped
    }

    mutating func stop() {
        flipped = false
        continuing = false
        startLevel = level
    }

    func shape(_ stroke: Stroke, from start: CGPoint) -> StreetShape {
        let hold = holding && assisted
        if !stroke.dragged && (shortTurn || hold) { return .follow }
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
    var canElevate: Bool { (status?.level ?? 0) >= elevationLevel() }
    var singleOneWay: Bool { road.backward == 0 && !paired }
}

extension StreetPreview {
    var fingerEnd: CGPoint { line.point(flipped ? 0 : line.count - 2) }

    var summary: String {
        let levels = fromLevel != toLevel ? "\(RoadOptions.name(fromLevel)) → \(RoadOptions.name(toLevel))"
            : toLevel > 0 ? RoadOptions.name(toLevel) : ""
        var pass = false, join = false
        for i in stride(from: 2, to: marks.count, by: 3) {
            if marks[i] == 5 { pass = true }
            if marks[i] == 3 { join = true }
        }
        return [levels, pass ? "Overpass" : "", join ? "Junction" : "", note]
            .filter { !$0.isEmpty }.joined(separator: " · ")
    }
}
