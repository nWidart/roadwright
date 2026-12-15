import Foundation

enum RoadMode: String, CaseIterable {
    case draw = "Draw"
    case upgrade = "Upgrade"
    case reshape = "Reshape"
}

extension Stroke {
    // A small wobble must still count as a tap on a one-way street.
    func roadEdit(_ mode: RoadMode, pin: RoadPin?) -> RoadEdit {
        let x = Float(point.x), y = Float(point.y)
        if mode == .upgrade {
            let path = dragged ? [origin] + trace : [point]
            return .upgrade(path: path.flatMap { [Float($0.x), Float($0.y)] })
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
        if let pin = roadPin {
            return pin.junction ? "Tap a new junction position" : "Tap where the road should bend"
        }
        if roadMode == .reshape { return "Drag a road to bend it or a junction to move it" }
        if road.backward == 0 { return "Drag with traffic · Tap a matching road to reverse" }
        return "Tap a road or drag along several to upgrade"
    }
}
