#if ORBIT_EXPLORATION && canImport(UIKit)
import MetalKit
import UIKit

// The plan stays legible above roofs and bridge decks. Both the main
// view and the magnifier draw it from the same simulation preview.
final class OrbitMarkup: UIView {
    private let session: Session
    private var camera: OrbitCamera?

    init(session: Session) {
        self.session = session
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        isOpaque = false
        contentMode = .redraw
    }

    required init?(coder: NSCoder) { nil }

    func display(_ view: OrbitCamera) {
        camera = view
        setNeedsDisplay()
    }

    override func draw(_ rect: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext(), let camera, let tool = session.orbitTool else { return }
        let center = CGPoint(x: bounds.midX, y: bounds.midY)
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        switch tool {
        case .street:
            OrbitRoadOverlay.draw(in: ctx, session: session, camera: camera, center: center)
        case .ramp, .layout:
            OrbitHighway.draw(in: ctx, session: session, camera: camera, center: center)
        case .grid:
            // Grids always lie on the ground plane.
            let zoom = camera.camera.zoom
            let ground = OrbitHighway.ground(camera: camera, center: center)
            let color = paint(session.roadRefused ? 0xde4946 : 0xffd84d)
            if let plan = session.roadPlan {
                let view = OrbitRoadProjection(camera: camera, center: center, levelHeight: 0)
                for road in plan.roads {
                    OrbitRoadOverlay.road(road.line, in: ctx, view: view, width: CGFloat(road.width),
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
        insets.bottom += 125
        let area = owner.bounds.inset(by: insets)
        guard min(area.width, area.height) > 40 else { hide(); return }
        let lens = Magnifier(finger: finger, bounds: area, avoiding: lines, previous: side)
        side = lens.side
        frame = lens.frame
        layer.cornerRadius = bounds.midX
        markup.frame = bounds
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
