import Foundation

struct RampSite {
    let point: CGPoint
    let level: Int32
    let direction: CGPoint

    static func nearest(_ stroke: Stroke, on kerbs: [RampKerb], road: UInt32?) -> RampSite? {
        var best: RampSite?
        var reach = max(8, CGFloat(stroke.reach))
        for kerb in kerbs where road == nil || kerb.road == road {
            for i in stride(from: 2, to: kerb.points.count, by: 2) {
                let a = kerb.points.point(i - 2), b = kerb.points.point(i)
                let dx = b.x - a.x, dy = b.y - a.y
                let length = hypot(dx, dy)
                guard length > 0 else { continue }
                let unit = CGPoint(x: dx / length, y: dy / length)
                let along = (stroke.point.x - a.x) * unit.x + (stroke.point.y - a.y) * unit.y
                let distance = min(length, max(0, along))
                let point = CGPoint(x: a.x + distance * unit.x, y: a.y + distance * unit.y)
                let gap = hypot(point.x - stroke.point.x, point.y - stroke.point.y)
                guard gap <= reach else { continue }
                reach = gap
                best = RampSite(point: point, level: kerb.level, direction: unit)
            }
        }
        return best
    }

    // Both ramps sit to the right of traffic. An entrance starts upstream.
    func suggestion(entering: Bool) -> CGPoint {
        let along: CGFloat = entering ? -120 : 120
        return CGPoint(x: point.x + direction.x * along - direction.y * 48,
                       y: point.y + direction.y * along + direction.x * 48)
    }

    func problem(at end: CGPoint, entering: Bool, draft: StreetPreview?) -> String? {
        let dx = end.x - point.x, dy = end.y - point.y
        let along = (dx * direction.x + dy * direction.y) * (entering ? -1 : 1)
        let across = dy * direction.x - dx * direction.y
        if hypot(dx, dy) < 30 { return "Too short · Move at least 30 m from the highway" }
        if across <= 0 { return "Stay on the right of the traffic arrows" }
        if along < hypot(dx, dy) / 2 {
            return entering ? "Start farther behind the merge · Keep within 60°"
                : "End farther ahead of the exit · Keep within 60°"
        }
        guard let draft else { return "Move the ramp end farther from the highway" }
        guard draft.allowed else { return draft.note }
        guard draft.fromLevel == level else { return "Choose a level stretch away from the bridge" }
        guard draft.pinHasLane else { return "No room for a speed-change lane · Move away from the junction" }
        return nil
    }
}

struct RampTool {
    var site: RampSite?
    var problem: String?
    var canBuild = false
}

extension RoadMode {
    var ramp: Bool { self == .exit || self == .entrance }
}

extension Session {
    func offersRamps(on road: UInt32?) -> Bool {
        guard let road else { return true }
        return map?.snapshot.rampKerbs.contains { $0.road == road } == true
    }

    func beginRamp(_ mode: RoadMode, road: UInt32? = nil, point: CGPoint? = nil) {
        guard mode.ramp, !loading, let slip = Self.roads.first(where: { $0.name == "Slip road" }),
              slip.level <= (status?.level ?? 1) else { return }
        street(slip, mode: mode)
        if let point { aimRamp(Stroke(point, zoom: camera?.zoom ?? 1), ended: true, road: road) }
    }

    var rampHint: String {
        if let problem = ramp.problem { return problem }
        guard ramp.site != nil, let preview else {
            return map?.snapshot.rampKerbs.isEmpty == true
                ? "Build a level motorway or expressway first" : "Tap a highlighted highway edge · Arrows show traffic"
        }
        let lane = roadMode == .entrance ? "Acceleration lane" : "Deceleration lane"
        let end = preview.snapped ? "Connected" : "Open end · Tap a road to connect"
        return "\(lane) · \(end) · $\(preview.cost)"
    }
}

extension Session {
    func rotateInterchange(by degrees: Int) {
        guard let choice = layoutChoice, choice.interchange, layout.released,
              let stroke = layout.stroke, layout.preview?.note != "On highway" else { return }
        let site = LayoutSite(choice, stroke)
        let angle = CGFloat(site.angle) + CGFloat(degrees) * .pi / 180
        var turn = Stroke(site.point, zoom: stroke.zoom)
        turn.move(CGPoint(x: site.point.x + 40 * cos(angle) / stroke.zoom,
                          y: site.point.y + 40 * sin(angle) / stroke.zoom))
        touch(turn, ended: true)
    }

    func interchangeHint(_ draft: LayoutPreview) -> String {
        if let choice = layoutChoice, choice.level > (status?.level ?? 1) {
            return "Preview only · Unlocks at level \(choice.level) · Drag to rotate"
        }
        switch draft.note {
        case "On highway": return "Aligned with highway · Through lanes connected"
        case "Another road is in the way of the interchange": return "Road in the way · Rotate or move the crossing"
        case "An interchange needs dry, flat land": return "Move all ramps onto dry, flat land"
        default: return draft.allowed ? "\(draft.note) · Open ends · Tap highway to align" : draft.note
        }
    }
}
