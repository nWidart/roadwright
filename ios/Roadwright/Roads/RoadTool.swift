import Foundation

enum RoadMode: String {
    case draw = "Draw"
    case upgrade = "Upgrade"
    case reshape = "Reshape"
    case grid = "Grid"
    case parallel = "Parallel"
    case paint = "Paint bus lane"
    case addLane = "Add lane"
    case addBus = "Add bus lane"
    case clearTraffic = "Clear traffic"

    var widening: Bool { self == .addLane || self == .addBus }
    var standalone: Bool { widening || self == .paint || self == .clearTraffic }
}

extension Stroke {
    // A small wobble must still count as a tap on a one-way street.
    func roadEdit(_ mode: RoadMode, pin: RoadPin?) -> RoadEdit {
        let x = Float(point.x), y = Float(point.y)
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
        return cost < 0 ? "\(note) · Refund $\(-cost)" : "\(note) · $\(cost)"
    }
}

extension Session {
    var roadRefused: Bool {
        roadPlan?.allowed == false || notice != nil
    }

    var roadHint: String {
        if let roadPlan { return roadPlan.feedback }
        if let notice { return notice }
        if roadMode == .grid { return grid.hint }
        if roadMode == .clearTraffic { return brush.hint }
        if roadMode == .paint { return "Tap or trace a kerb to reserve or reopen a lane" }
        if roadMode.widening {
            return roadPin == nil ? "Tap a kerb or drag along it" : "Hold to preview the end · Lift to widen"
        }
        if let pin = roadPin {
            return pin.junction ? "Tap a new junction position" : "Tap where the road should bend"
        }
        if roadMode == .reshape { return "Drag a road to bend it or a junction to move it" }
        if road.backward == 0 { return "Drag with traffic · Tap a matching road to reverse" }
        return "Tap a road or drag along several to upgrade"
    }
}
