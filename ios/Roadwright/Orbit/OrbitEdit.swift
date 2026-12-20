import Foundation

enum OrbitTool {
    case street, ramp, layout, grid
}

extension Session {
    var orbitTool: OrbitTool? {
        if layoutRequest != nil { return .layout }
        guard bar == .street else { return nil }
        if roadMode.ramp { return .ramp }
        if roadMode == .grid { return .grid }
        return roadMode == .draw ? .street : nil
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
    private let gesture: Int
    private let layout: LayoutSite?
    private let ramp: RampSite?
    private let rampEnd: CGPoint?
    private var submitted = false
    private var finished = false
    private var stroke: Stroke
    private(set) var finger: CGPoint?

    init?(session: Session, camera: OrbitCamera, center: CGPoint, screen: CGPoint) {
        guard let tool = session.orbitTool, !session.loading, let map = session.map else { return nil }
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
        stroke = input.begin(screen)
        // Do not replace a confirmed layout or ramp when a second finger
        // is about to land. A drag, hold or release will begin a new preview.
        if tool == .street { submit(screen, ended: false) }
    }

    var active: Bool {
        !finished && !session.loading && gesture == session.gesture && session.orbitTool == tool
    }

    func hold(at screen: CGPoint) {
        guard active, !stroke.dragged else { return }
        stroke.placingPin = true
        finger = screen
        if !submitted { submit(screen, ended: false) }
    }

    func update(_ screen: CGPoint, ended: Bool) {
        guard active else { return }
        input.move(&stroke, to: screen)
        if stroke.dragged || stroke.placingPin { finger = screen }
        if ended || submitted || stroke.dragged { submit(screen, ended: ended) }
        finished = ended
    }

    private func submit(_ screen: CGPoint, ended: Bool) {
        submitted = true
        guard tool == .ramp, let map = session.map else {
            session.touch(stroke, ended: ended)
            return
        }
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

    func cancel() {
        guard active else { return }
        finished = true
        guard submitted else { return }
        session.cancelTouch(navigating: true)
        // A cancelled drag can displace an existing preview. Ask Rust to
        // validate it again, since only its latest preview ID can be built.
        if let layout {
            session.touch(Stroke(layout.point, zoom: layout.zoom), ended: true)
        } else if let ramp {
            session.restoreRamp(ramp, end: rampEnd, zoom: camera.camera.zoom)
        }
    }
}
