import Foundation

enum RoadMode: String {
    case exit = "Add exit"
    case entrance = "Add entrance"
    case draw = "Draw"
    case upgrade = "Upgrade"
    case reshape = "Reshape"
    case grid = "Grid"
    case parallel = "Parallel"
    case paint = "Paint bus lane"
    case removeLane = "Remove lane"
    case addLane = "Add lane"
    case addBus = "Add bus lane"
    case smallBrush = "Small brush"
    case largeBrush = "Large brush"
    case slips = "Roundabout slips"
    case clearTraffic = "Clear traffic"

    var confirmation: String {
        switch self {
        case .upgrade: "Apply"
        case .removeLane: "Remove"
        case .smallBrush, .largeBrush: "Cut"
        default: "Build"
        }
    }

    var widening: Bool { self == .addLane || self == .addBus }
    var cutting: Bool { self == .smallBrush || self == .largeBrush }
    var confirms: Bool { cutting || self == .slips || self == .removeLane || widening }
    var standalone: Bool { ramp || confirms || self == .paint || self == .clearTraffic }
}

extension Stroke {
    // A small wobble must still count as a tap on a one-way street.
    func roadEdit(_ mode: RoadMode, pin: RoadPin?) -> RoadEdit {
        let x = Float(point.x), y = Float(point.y)
        if mode.cutting { return .brush(path: roadPath, large: mode == .largeBrush) }
        if mode == .removeLane { return .removeLane(x: x, y: y) }
        if mode == .slips { return .slips(x: x, y: y) }
        if mode == .upgrade { return .upgrade(path: roadPath) }
        if mode == .paint { return .paint(path: roadPath) }
        if mode.widening {
            let from = dragged ? origin : point
            return .lane(a: pin?.pickX ?? Float(from.x), b: pin?.pickY ?? Float(from.y),
                         x: x, y: y, bus: mode == .addBus)
        }
        if let pin {
            return .reshape(a: pin.pickX, b: pin.pickY, x: x, y: y)
        }
        if dragged {
            return .reshape(a: Float(origin.x), b: Float(origin.y), x: x, y: y)
        }
        return .pick(x: x, y: y)
    }
}

extension RoadPlan {
    var feedback: String {
        guard allowed && !roads.isEmpty else { return note }
        if let finished { return finished.words }
        return (cost < 0 ? "\(note) · Refund $\(-cost)" : "\(note) · $\(cost)") + upkeepNote(upkeep)
    }
}

extension Session {
    var roadRefused: Bool {
        ramp.problem != nil || roadPlan?.allowed == false || notice != nil
    }

    var roadHint: String {
        if roadMode.ramp { return rampHint }
        if let roadPlan { return roadPlan.feedback }
        if let notice { return notice }
        if roadMode == .grid { return grid.hint }
        if roadMode == .clearTraffic { return brush.hint }
        if roadMode.cutting { return "Brush over roads, then tap Cut" }
        if roadMode == .removeLane { return "Tap a highway or street edge to preview one lane" }
        if roadMode == .slips { return "Tap the centre of a four-way roundabout" }
        if roadMode == .paint { return "Tap or trace a kerb to reserve or reopen a lane" }
        if roadMode.widening {
            return roadPin == nil ? "Tap a kerb or drag along it" : "Tap the end to preview · Check the highlighted side"
        }
        if let pin = roadPin {
            return pin.junction ? "Tap a new junction position" : "Tap where the road should bend"
        }
        if roadMode == .reshape { return "Drag a road to bend it or a junction to move it" }
        if road.backward == 0 { return "Drag with traffic · Tap a matching road to reverse" }
        return "Tap a road or drag along several to upgrade"
    }
}

extension Session {
    static func openRoadGroup(_ group: UInt32, level: UInt32) -> UInt32 {
        if group == 3 || group == 4 { return group }
        return roads.contains { $0.group == group && $0.level <= level } ? group : 0
    }
}
