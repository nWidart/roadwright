#if canImport(UIKit)
import MetalKit
import UIKit

// The plan stays legible above roofs and bridge decks. Both the main
// view and the magnifier draw it from the same simulation preview.
final class OrbitMarkup: UIView {
    private let session: Session
    private var camera: OrbitCamera?
    private var blend: CGFloat = 1
    var planner: AreaPlanner?
    var site: LandSiteMark?

    init(session: Session) {
        self.session = session
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        isOpaque = false
        contentMode = .redraw
    }

    required init?(coder: NSCoder) { nil }

    var bottomInset: CGFloat {
        if session.bar == .clipboard && !session.clipboard.pasting { return 154 }
        return session.site?.allowed == true ? 125 + max(15, session.placingHeight - 28) : 125
    }

    func display(_ view: OrbitCamera, blend: CGFloat = 1) {
        self.blend = blend
        camera = view
        setNeedsDisplay()
    }

    override func draw(_ rect: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext(), let camera else { return }
        if let planner {
            planner.draw(in: ctx, bounds: bounds, camera: camera)
            return
        }
        let center = CGPoint(x: bounds.midX, y: bounds.midY)
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        guard let map = session.map else { return }
        let ground = OrbitHighway.ground(camera: camera, center: center)
        let inspection = OrbitInspection(camera: camera, center: center, map: map)
        let study = session.mapStudy
        if study.field != nil {
            ctx.saveGState()
            ctx.concatenate(ground)
            study.drawField(in: ctx)
            ctx.restoreGState()
        }
        if let overlay = session.overlay {
            ctx.saveGState()
            if let survey = overlay.survey {
                overlay.drawDemand(survey, in: ctx, zoom: camera.camera.zoom, projection: ground)
            } else {
                ctx.concatenate(ground)
                overlay.draw(in: ctx, zoom: camera.camera.zoom, lift: inspection.levelOffset)
            }
            ctx.restoreGState()
            overlay.drawNames(in: ctx, view: bounds, ground: ground)
        }
        // Over the signs and the tools, as on the flat map.
        defer { site?.draw(in: ctx, metre: camera.camera.zoom) { camera.project($0, center: center) } }
        let projection = inspection.projection
        session.sketchedStreet?.draw(in: ctx, metre: camera.camera.zoom, point: 1) {
            projection.point($0, level: 0)
        }
        let active = session.orbitTool
        if camera.camera.zoom >= 0.85 && (active == nil || active == .junction) {
            JunctionMap.controls(map.snapshot.signs, in: ctx, zoom: 1, project: projection.point)
            JunctionMap.controls(session.status?.lamps ?? [], in: ctx, zoom: 1, project: projection.point)
        }
        // Over the signs, which would hide the number of a ring.
        if !study.rings.isEmpty {
            ctx.saveGState()
            ctx.concatenate(ground)
            study.drawRings(in: ctx, zoom: camera.camera.zoom, ground: ground, lift: inspection.levelOffset)
            ctx.restoreGState()
        }
        guard let tool = active else {
            if let detail = session.inspector.detail, let status = session.status {
                detail.draw(in: ctx, status: status, zoom: 1, blend: blend, view: inspection)
            }
            drawAreaPins(map.townPins, in: ctx, bounds: bounds, ground: ground)
            return
        }
        // The finished look comes first, so the tools draw no road of their own.
        if let plan = session.plannedWork {
            ctx.saveGState()
            ctx.concatenate(ground)
            let art = PlanPainter(ctx, zoom: camera.camera.zoom, lane: CGFloat(map.snapshot.laneWidth), lift: inspection.levelOffset)
            art.draw(session.ramp.problem == nil ? plan : plan.refused(art.art.colours.REFUSED))
            ctx.restoreGState()
        }
        switch tool {
        case .building, .clipboard:
            OrbitBuildings.draw(in: ctx, session: session, camera: camera, center: center)
        case .bulldoze where session.selection != nil || session.plotPreview != nil:
            OrbitBuildings.draw(in: ctx, session: session, camera: camera, center: center)
        case .bulldoze, .roadChange:
            OrbitRoadChanges.draw(in: ctx, session: session, camera: camera, center: center)
        case .junction:
            let selected = session.junction.panel?.node ?? session.junction.hover
            JunctionMap.targets(map.snapshot.junctions, selected: selected, in: ctx, zoom: 1, project: projection.point)
        case .buses:
            session.transit.drawRoutes(in: ctx, zoom: 1, project: projection.point, ground: ground)
            session.transit.drawStops(in: ctx, zoom: 1) { projection.point($0, level: 0) }
        case .street:
            OrbitRoadOverlay.draw(in: ctx, session: session, camera: camera, center: center)
        case .ramp, .layout:
            OrbitHighway.draw(in: ctx, session: session, camera: camera, center: center)
        case .grid:
            // Grids always lie on the ground plane.
            let zoom = camera.camera.zoom
            let color = paint(session.roadRefused ? 0xde4946 : 0xffd84d)
            if let plan = session.roadPlan {
                guard plan.finished == nil else { return }
                for road in plan.roads {
                    OrbitRoadOverlay.road(road.line, in: ctx, view: projection, width: CGFloat(road.width),
                                          oneWay: false, from: 0, to: 0, allowed: !session.roadRefused)
                }
                ctx.concatenate(ground)
                plan.drawBuildingEffects(in: ctx, zoom: zoom)
            } else {
                ctx.concatenate(ground)
                session.grid.draw(in: ctx, block: session.blockSize, zoom: zoom, colour: color) {
                    MapHighlight.ring(ctx, at: $0, radius: 8, color: color, zoom: zoom)
                }
            }
        }
    }
}

// Render directly into a small drawable. Never read a full frame back
// from the GPU or construct a second copy of the town mesh.
final class OrbitLens: MTKView {
    private let markup: OrbitMarkup
    private var side: Magnifier.Side?
    private var camera: OrbitCamera?
    private weak var owner: OrbitView?
    private let dot = UIView(frame: CGRect(x: 0, y: 0, width: 4, height: 4))

    init(owner: OrbitView, session: Session) {
        self.owner = owner
        markup = OrbitMarkup(session: session)
        super.init(frame: .zero, device: owner.device)
        depthStencilPixelFormat = owner.depthStencilPixelFormat
        depthStencilStorageMode = owner.depthStencilStorageMode
        sampleCount = owner.sampleCount
        clearColor = owner.clearColor
        isPaused = true
        enableSetNeedsDisplay = true
        isUserInteractionEnabled = false
        clipsToBounds = true
        layer.borderWidth = 3
        layer.borderColor = UIColor.white.cgColor
        dot.backgroundColor = paint(0x2b3350)
        dot.layer.cornerRadius = 2
        addSubview(markup)
        addSubview(dot)
    }

    required init(coder: NSCoder) { fatalError("Use init(owner:session:)") }

    func display(_ view: OrbitCamera, at finger: CGPoint, avoiding lines: [[CGPoint]]) {
        guard let owner else { return }
        var insets = owner.window?.safeAreaInsets ?? owner.safeAreaInsets
        insets.bottom += markup.bottomInset
        let area = owner.bounds.inset(by: insets)
        guard min(area.width, area.height) > 40 else { hide(); return }
        let lens = Magnifier(finger: finger, bounds: area, avoiding: lines, previous: side)
        side = lens.side
        frame = lens.frame
        layer.cornerRadius = bounds.midX
        markup.frame = bounds
        markup.site = owner.siteMark
        dot.center = CGPoint(x: bounds.midX, y: bounds.midY)
        let zoomed = view.magnified(at: finger, center: CGPoint(x: owner.bounds.midX, y: owner.bounds.midY))
        camera = zoomed
        markup.display(zoomed)
        isHidden = false
        setNeedsDisplay()
    }

    func hide() {
        side = nil
        isHidden = true
    }

    override func draw(_ rect: CGRect) {
        if let camera { owner?.render(in: self, camera: camera) }
    }
}
#endif
