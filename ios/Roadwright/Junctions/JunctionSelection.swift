import Foundation

struct JunctionSelection {
    var hover: UInt32?
    var panel: JunctionView?
    // Where the panel lies on the screen.
    var sheet: CGRect?
    // A report that names a lane opens the lanes instead of the signs.
    var lanesFirst = false
    // Only while the player looks at the lights.
    var lights: LightsNow?
    var busy = false
    var message: String?

    mutating func refused(_ edit: JunctionEdit, at junction: JunctionView) {
        guard case .link = edit else { return }
        message =
            junction.motorway
            ? "Keep motorway lanes straight and clear of crossing traffic."
            : "Keep at least one way out of each road."
    }

    // Keep a finger-sized target at every zoom, including small streets.
    static func nearest(_ stroke: Stroke, in points: [JunctionPoint]) -> UInt32? {
        var reach: CGFloat = 24
        var node: UInt32?
        for point in points {
            let distance = stroke.screenDistance(to: CGPoint(x: CGFloat(point.x), y: CGFloat(point.y)), level: point.level)
            if distance <= reach {
                reach = distance
                node = point.node
            }
        }
        return node
    }
}

// A junction and the panel that can cover it.
struct JunctionSight: Equatable {
    let site: JunctionPoint
    let sheet: CGRect
}

extension JunctionView {
    var turnShape: UInt32 { Set(lanes.map(\.road)).count == 3 ? 1 : 0 }

    // Spell out turn names for VoiceOver and fonts without the return arrow.
    var trafficSummary: String {
        demand.replacingOccurrences(of: "←", with: "Left")
            .replacingOccurrences(of: "↑", with: "Straight")
            .replacingOccurrences(of: "→", with: "Right")
            .replacingOccurrences(of: "↩", with: "U-turn")
    }

    var approaches: [JunctionLane] { entries.filter { $0.index == 0 } }
    var entries: [JunctionLane] {
        lanes.filter(\.incoming).sorted {
            ($0.compass, $0.road, $0.index) < ($1.compass, $1.road, $1.index)
        }
    }
    // Turn indices follow the simulation's exit order.
    var exits: [JunctionLane] { lanes.filter { !$0.incoming } }
}

extension JunctionLane {
    // The map's y axis points south. Name the arm, not the way the car faces.
    var bearing: CGFloat {
        let angle = atan2(CGFloat(dy), CGFloat(dx)) + (incoming ? .pi : 0) + .pi / 2
        return (angle + 2 * .pi).truncatingRemainder(dividingBy: 2 * .pi)
    }
    var compass: Int { Int((bearing * 4 / .pi).rounded()) % 8 }
    var direction: String {
        let names = ["North", "NE", "East", "SE", "South", "SW", "West", "NW"]
        return names[compass]
    }
    var label: String { count > 1 ? "\(direction) · \(index + 1)" : direction }
}

extension SignalPhase {
    func serves(_ lane: UInt32) -> Bool { movements.contains { $0.entry == lane } }
}

// Rust sends kind, x, y, angle, elevation and lane for every sign or lamp.
struct JunctionControl {
    static let stride = 6
    let kind: Int
    let point: CGPoint
    // The way traffic goes past it, clockwise from the x axis.
    let facing: CGFloat

    init(_ values: [Float], at i: Int) {
        kind = Int(values[i])
        point = values.point(i + 1)
        facing = CGFloat(values[i + 3])
    }

    // The corners of a sign one unit across from its middle. The point of a
    // triangle and a corner of a diamond show the way traffic goes.
    static func corners(_ kind: Int, facing: CGFloat) -> [CGPoint] {
        let sides = kind == 4 ? 3 : kind == 5 ? 8 : 4
        let first = kind == 5 ? facing + .pi / 8 : facing
        return (0..<sides).map { index in
            let a = first + CGFloat(index) * 2 * .pi / CGFloat(sides)
            return CGPoint(x: cos(a), y: sin(a))
        }
    }
}

extension JunctionLane {
    // Keep indices into the original exits. Only change the display order.
    var exitOrder: [Int] {
        turns.indices.filter { turns[$0] != 0 } + turns.indices.filter { turns[$0] == 0 }
    }
}

extension SignalPhase {
    var turnSummary: String {
        let names = ["U-turn", "Left", "Straight", "Right"]
        return [1, 2, 3, 0].filter { turns.contains(UInt32($0)) }.map { names[$0] }.joined(separator: " · ")
    }
}

extension Session {
    // The panel leaves room above it on a screen that stands up, and beside it on
    // a wide one. Nothing when it leaves neither.
    var junctionSight: JunctionSight? {
        guard bar == .junction, let node = junction.panel?.node, var sheet = junction.sheet,
              let site = map?.snapshot.junctions.first(where: { $0.node == node }) else { return nil }
        if sheet.minY < 150 {
            guard sheet.minX > 100 else { return nil }
            // No way out over the top, so the junction goes to the side.
            sheet = CGRect(x: sheet.minX, y: -10_000, width: sheet.width, height: sheet.maxY + 10_000)
        }
        return JunctionSight(site: site, sheet: sheet)
    }

    func previewJunction(_ choice: LayoutChoice) {
        guard let panel = junction.panel, !junction.busy,
              let site = map?.snapshot.junctions.first(where: { $0.node == panel.node }) else { return }
        chooseLayout(choice)
        guard layoutChoice?.index == choice.index else { return }
        touch(site.stroke, ended: true)
    }

    func previewSlips(_ slip: RoadChoice) {
        guard let centre = junction.panel?.ring, !junction.busy else { return }
        street(slip, mode: .slips)
        guard bar == .street && roadMode == .slips else { return }
        touch(centre.stroke, ended: true)
    }
}

private extension JunctionPoint {
    // Use the smallest snap radius for an exact map location.
    var stroke: Stroke { Stroke(CGPoint(x: CGFloat(x), y: CGFloat(y)), zoom: 6) }
}
