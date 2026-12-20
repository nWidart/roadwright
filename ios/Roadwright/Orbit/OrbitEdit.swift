import Foundation

enum OrbitTool {
    case street, ramp, layout, grid, roadChange, building, bulldoze, clipboard, junction, buses
}

extension Session {
    var orbitTool: OrbitTool? {
        switch bar {
        case .play, .menu: return nil
        case .layout: return .layout
        case .building: return .building
        case .removeRoad: return .bulldoze
        case .junction: return .junction
        case .clipboard: return .clipboard
        case .buses: return .buses
        case .street:
            if roadMode.ramp { return .ramp }
            if roadMode == .parallel { return .layout }
            if roadMode == .grid { return .grid }
            return roadMode == .draw ? .street : .roadChange
        }
    }
}

// One finger owns one stroke until release or cancellation. Keep its projection
// fixed even if the worker publishes a new snapshot partway through the drag.
@MainActor
final class OrbitEdit {
    private let session: Session
    private let tool: OrbitTool
    private let camera: OrbitCamera
    private let center: CGPoint
    private let input: OrbitRoadInput
    private let changes: OrbitRoadChanges?
    private let restore: (() -> Void)?
    private let gesture: Int
    private let layout: LayoutSite?
    private let ramp: RampSite?
    private let rampEnd: CGPoint?
    private var submitted = false
    private var finished = false
    private var stroke: Stroke
    private(set) var finger: CGPoint?

    init?(session: Session, camera: OrbitCamera, center: CGPoint, screen: CGPoint) {
        guard session.drawing, let tool = session.orbitTool, !session.loading, let map = session.map else { return nil }
        self.session = session
        self.camera = camera
        self.center = center
        self.tool = tool
        gesture = session.gesture
        layout = session.layout.released ? session.layout.site : nil
        ramp = session.ramp.site
        rampEnd = session.preview.flatMap { $0.line.count >= 4 ? $0.fingerEnd : nil }
        // A small vertical drift is still a tap even at the lowest tilt.
        // Only streets use level selection and endpoint assistance.
        var options = tool == .street ? session.options : RoadOptions(assisted: false)
        if session.start == nil { options.startLevel = options.level }
        input = OrbitRoadInput(camera: camera, center: center, map: map,
                               options: options, paired: session.paired)
        changes = tool == .roadChange || tool == .bulldoze
            ? OrbitRoadChanges(camera: camera, center: center, map: map,
                               mode: tool == .bulldoze ? nil : session.roadMode) : nil
        restore = session.previousConfirmation()
        stroke = changes?.begin(screen) ?? input.begin(screen)
        // Do not replace a confirmed layout or ramp when a second finger
        // is about to land. A drag, hold or release will begin a new preview.
        if tool == .street { submit(screen, ended: false) }
    }

    var active: Bool {
        !finished && session.drawing && !session.loading && gesture == session.gesture && session.orbitTool == tool
    }

    func hold(at screen: CGPoint) {
        guard active, !stroke.dragged else { return }
        stroke.placingPin = true
        finger = screen
        if !submitted { submit(screen, ended: false) }
    }

    func update(_ screen: CGPoint, ended: Bool) {
        guard active else { return }
        if let changes { changes.move(&stroke, to: screen) }
        else { input.move(&stroke, to: screen) }
        if stroke.dragged || stroke.placingPin { finger = screen }
        if ended || submitted || stroke.dragged { submit(screen, ended: ended) }
        finished = ended
    }

    private func submit(_ screen: CGPoint, ended: Bool) {
        submitted = true
        guard tool == .ramp else {
            session.touch(target(at: screen), ended: ended)
            return
        }
        let map = input.map
        let zoom = camera.camera.zoom
        if ramp == nil {
            let pick = OrbitHighway.rampPick(screen, camera: camera, center: center, map: map)
            session.aimRamp(Stroke(pick?.point ?? stroke.point, zoom: zoom), ended: ended,
                            road: pick?.road ?? UInt32.max)
        } else {
            let end = OrbitHighway.rampEnd(screen, camera: camera, center: center, map: map)
            session.aimRamp(Stroke(end, zoom: zoom), ended: ended)
        }
    }

    // A roof under the finger can be far from its plot on the ground.
    // Placement and the destination of a move still use the ground plane.
    private func target(at screen: CGPoint) -> Stroke {
        let selecting = session.buildingTool == .remove || (session.buildingTool == .move && session.selection == nil)
        guard tool == .bulldoze || selecting else { return stroke }
        guard let hit = OrbitBuildings.hit(screen, camera: camera, center: center, map: input.map),
              hit.height >= (stroke.orbitHeight ?? -1) else { return stroke }
        var pick = Stroke(hit.point, zoom: stroke.zoom)
        pick.orbitBuilding = true
        pick.orbitRoad = .max
        return pick
    }

    func cancel() {
        guard active else { return }
        finished = true
        guard submitted else { return }
        session.cancelTouch(navigating: true)
        restore?()
        // A cancelled drag can displace an existing preview. Ask Rust to
        // validate it again, since only its latest preview ID can be built.
        if let layout {
            session.touch(Stroke(layout.point, zoom: layout.zoom), ended: true)
        } else if let ramp {
            session.restoreRamp(ramp, end: rampEnd, zoom: camera.camera.zoom)
        }
    }
}
