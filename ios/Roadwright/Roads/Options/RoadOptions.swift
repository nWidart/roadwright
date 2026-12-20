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

    // Only suggest a spacing where straight sections overlap. Use the
    // current map so Undo and edits immediately change the suggestion.
    static func parallelGap(_ line: [Float], roads: [Float]) -> Int? {
        guard line.count == 4 else { return nil }
        let dx = line[2] - line[0], dy = line[3] - line[1]
        let length = hypot(dx, dy)
        guard length > 0 else { return nil }
        var best: Float?
        var i = 0
        while i < roads.count {
            let count = Int(roads[i])
            defer { i += 3 + count * 2 }
            guard count == 2 else { continue }
            let ax = roads[i + 3] - line[0], ay = roads[i + 4] - line[1]
            let bx = roads[i + 5] - line[0], by = roads[i + 6] - line[1]
            let gap = abs(dx * ay - dy * ax) / length
            guard gap >= 1, gap <= 100, gap < (best ?? .infinity),
                  abs(dx * (by - ay) - dy * (bx - ax)) / length < 0.1 else { continue }
            let a = ax * dx + ay * dy, b = bx * dx + by * dy
            if max(a, b) > 0 && min(a, b) < length * length { best = gap }
        }
        return best.map { Int($0.rounded()) }
    }

    var summary: String { feedback(roads: []) }

    func feedback(roads: [Float]) -> String {
        let levels: String
        if fromLevel == toLevel {
            levels = toLevel == 0 ? "" : RoadOptions.name(toLevel)
        } else {
            let action = toLevel > fromLevel ? "Climb" : "Descend"
            levels = "\(action) from \(RoadOptions.name(fromLevel)) to \(RoadOptions.name(toLevel))"
        }
        var details = [levels]
        if allowed {
            let kinds = stride(from: 2, to: marks.count, by: 3).map { marks[$0] }
            if note.contains("Radius") { details.append("Bend") }
            if kinds.contains(5) { details.append("Overpass") }
            if kinds.contains(3) || kinds.contains(2) {
                details.append("Junction")
            } else if snapped {
                details.append("Connected")
            } else if paths.isEmpty, let gap = Self.parallelGap(line, roads: roads) {
                details.append("Parallel · \(gap) m apart")
            } else if !guides.isEmpty {
                details.append("Aligned")
            }
        } else {
            details.append(remedy)
        }
        details.append(note)
        return details.filter { !$0.isEmpty }.joined(separator: " · ")
    }

    private var remedy: String {
        if note.hasPrefix("Too steep") { return "Extend the ramp or lower the height change" }
        if note.hasPrefix("Too tight") { return "Make a wider bend" }
        if note.hasPrefix("Too sharp") { return "Meet the road closer to 90°" }
        if note.hasPrefix("Too short") { return "Move the end farther away" }
        return ""
    }
}
