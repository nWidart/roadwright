import SwiftUI

struct TownSurface: UIViewRepresentable {
    @ObservedObject var session: Session

    var connect: ((MapView) -> Void)?

    func makeUIView(context: Context) -> MapView {
        let map = MapView(session)
        connect?(map)
        return map
    }
    func updateUIView(_ view: MapView, context: Context) {
        #if ZOOM_BENCHMARK
        ZoomBenchmark.frame.updates += 1
        #endif
        view.refresh()
    }
}

func paint(_ rgb: Int) -> UIColor {
    UIColor(
        red: CGFloat(rgb >> 16) / 255, green: CGFloat(rgb >> 8 & 255) / 255,
        blue: CGFloat(rgb & 255) / 255, alpha: 1)
}

// Touch handling stays on MapView. One transparent surface lies above the
// cached ground and below the live traffic. While the game plays, another
// lies over the traffic, with the signs, the bus stops and the names of the towns.
private final class MapCanvas: UIView {
    var render: ((CGContext) -> Void)?

    override func draw(_ rect: CGRect) {
        if let ctx = UIGraphicsGetCurrentContext() { render?(ctx) }
    }
}

final class MapView: UIView {
    private let ink = paint(0x2b3350)
    private let session: Session
    var planner: AreaPlanner?
    private let overlay = OverlayView()
    private let ground = FlatMapView()
    private let canvas = MapCanvas()
    private let art = MapArtwork()
    private let traffic = TrafficView()
    private let labels = MapCanvas()
    private let letterPins = LetterPins()
    private let bubbles = MapBubbles()
    private var displayedStudy = 0
    private var displayedJunction: UInt32?
    private var heldCamera: Camera?
    private weak var displayedMap: MapPaths?
    private var displayedSketch: SuggestedStreet?
    private var displayedCamera: Camera?
    private var displayedBuses: Int?
    private var siteMark: LandSiteMark?
    private var finger: CGPoint?
    private var lensSide: Magnifier.Side?
    private var backdrop: (map: MapPaths, camera: Camera, size: CGSize, image: UIImage)?
    private var fingers = Set<UITouch>()
    private var tap = IdleTap()
    private var stroke: Stroke?
    private var hold: Task<Void, Never>?
    private var openingFrame: CGRect?
    private var overlaysLanes: Bool?
    private var displayedSheet: CGRect?
    private var displayedSight: JunctionSight?
    private var viewCamera: Camera {
        if let c = planner?.camera ?? session.camera, abs(c.x) < 1e6, abs(c.y) < 1e6 {
            return Camera(x: c.x, y: c.y, zoom: max(0.03, min(8, c.zoom)))
        }
        if planner == nil, let openingFrame {
            var room = bounds.inset(by: safeAreaInsets)
            room.size.height = max(1, room.height - 100)
            var camera = Camera.fitting(openingFrame, in: room)
            camera.y += (bounds.midY - room.midY) / camera.zoom
            return camera
        }
        let tile = session.map?.snapshot.tiles ?? [0, 0, 0, 1040]
        return Camera(x: Double(tile[1]), y: Double(tile[2]),
                      zoom: max(0.03, min(bounds.width, bounds.height) / Double(tile[3])))
    }

    func keepCamera() {
        guard session.camera == nil else { return }
        session.camera = viewCamera
        session.saveCamera()
    }

    init(_ session: Session) {
        self.session = session
        super.init(frame: .zero)
        ground.onScene = { [weak self] in
            self?.backdrop = nil
            self?.redraw()
            self?.updateOverlay()
        }
        ground.onLife = { [weak self] in
            guard let self else { return }
            guard traffic.isHidden else { return traffic.setNeedsDisplay() }
            backdrop = nil
            redraw()
        }
        canvas.render = { [weak self] ctx in self?.drawScene(ctx) }
        labels.render = { [weak self] ctx in self?.drawLabels(ctx) }
        labels.isHidden = true
        for surface in [canvas, labels] {
            surface.isUserInteractionEnabled = false
            surface.isOpaque = false
            surface.contentMode = .redraw
        }
        addSubview(ground)
        addSubview(canvas)
        backgroundColor = FlatMapView.grass
        isMultipleTouchEnabled = true
        traffic.isOpaque = false
        traffic.isUserInteractionEnabled = false
        traffic.isHidden = true
        traffic.contentMode = .redraw
        traffic.render = { [weak self] ctx in
            guard let self else { return }
            let camera = viewCamera
            transform(ctx, camera: camera, center: midpoint)
            drawTraffic(ctx, zoom: camera.zoom, blend: self.session.trafficBlend(), alone: true)
        }
        addSubview(overlay)
        addSubview(traffic)
        addSubview(labels)
        addSubview(bubbles)
        addSubview(letterPins)
    }

    private func redraw() {
        #if ZOOM_BENCHMARK
        let start = CACurrentMediaTime()
        let cpu = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
        #endif
        ground.update(session.map, camera: viewCamera, screenScale: traitCollection.displayScale)
        #if ZOOM_BENCHMARK
        // Include layer selection and positioning with the foreground draw.
        let elapsed = (CACurrentMediaTime() - start) * 1000
        ZoomBenchmark.frame.staticMs += elapsed
        ZoomBenchmark.frame.drawMs += elapsed
        ZoomBenchmark.frame.cpuMs += Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - cpu) / 1e6
        #endif
        canvas.setNeedsDisplay()
        if !labels.isHidden { labels.setNeedsDisplay() }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if ground.frame != bounds {
            displayedCamera = nil
            // The card may have moved before the map did.
            displayedSheet = nil
            displayedSight = nil
        }
        ground.frame = bounds
        canvas.frame = bounds
        overlay.frame = bounds
        traffic.frame = bounds
        labels.frame = bounds
        letterPins.frame = bounds
        bubbles.frame = bounds
        refresh()
    }

    // Adjust once when the card appears or grows, or the phone turns. Leave
    // subsequent pans alone.
    private func revealSelection() {
        let inspector = session.inspector
        guard displayedSheet != inspector.sheet else { return }
        displayedSheet = inspector.sheet
        guard let frame = inspector.sheet else { return }
        let camera = viewCamera, center = midpoint
        let next = session.revealing(camera, above: convert(frame, from: nil), center: center)
        guard next != camera else { return }
        DispatchQueue.main.async { [weak self] in
            guard let self, self.session.inspector.request == inspector.request,
                  self.displayedSheet == frame, self.midpoint == center, self.fingers.isEmpty,
                  self.viewCamera == camera else { return }
            if inspector.routeOnly { self.session.inspector.routeView = next }
            self.session.camera = next
        }
    }

    // Bring the picked junction out from under its panel, once.
    private func revealJunction() {
        let sight = session.junctionSight
        guard displayedSight != sight else { return }
        displayedSight = sight
        guard let sight, let site = session.map?.snapshot.junctions.first(where: { $0.node == sight.node }) else { return }
        let camera = viewCamera, center = midpoint
        let next = camera.revealing(CGPoint(x: CGFloat(site.x), y: CGFloat(site.y)), above: convert(sight.sheet, from: nil),
                                    center: center)
        guard next != camera else { return }
        DispatchQueue.main.async { [weak self] in
            guard let self, self.displayedSight == sight, self.midpoint == center, self.fingers.isEmpty,
                  self.viewCamera == camera else { return }
            self.session.camera = next
        }
    }

    // The town also runs behind the panel of a junction.
    private var pickedJunction: UInt32? { session.bar == .junction ? session.junction.panel?.node : nil }

    // The state of the buses to draw, if they show.
    private var buses: Int? { session.bar == .buses ? session.transitChanges : nil }

    func refresh() {
        ground.covered = planner == nil && session.planningAreas
        if session.loading { openingFrame = nil }
        if planner == nil && !session.loading {
            // Keep the opening scale stable as the player adds roads.
            if openingFrame == nil { openingFrame = session.map?.openingFrame }
            revealSelection()
            revealJunction()
        }
        let playing = session.playing
        let study = session.mapStudy
        updateStudy()
        let site = planner == nil ? session.landSite : nil
        let moved = siteMark?.site != site
        if moved { siteMark = site.map(LandSiteMark.init) }
        let labelled = buses != nil || site != nil || pickedJunction != nil || (planner == nil && !study.rings.isEmpty) || session.map.map {
            !$0.townPins.isEmpty || JunctionMap.shows($0.snapshot.signs, zoom: viewCamera.zoom)
        } ?? false
        labels.isHidden = !playing || !labelled
        // A picture as large as the screen takes a lot of memory.
        if labels.isHidden { labels.layer.contents = nil }
        // On pause, draw the exact pose in the map again so the editing
        // tools and magnifier can draw on top of it.
        if !playing || traffic.isHidden || displayedMap !== session.map || displayedCamera != viewCamera
            || displayedSketch != session.sketchedStreet || displayedBuses != buses || displayedStudy != study.version
            || displayedJunction != pickedJunction || moved {
            redraw()
        }
        let camera = viewCamera
        bubbles.mark(planner?.marks ?? session.mapMarks, ground: camera.ground(center: midpoint))
        ground.look()
        let highway = planner == nil && session.bar == .play && session.inspector.detail?.frame.road != nil
        ground.tap(highway ? session.inspector.pickedPoint : nil)
        letterPins.isHidden = planner != nil || session.bar != .play || session.loading
        if !letterPins.isHidden { letterPins.update(session, camera: viewCamera, center: midpoint) }
        session.updateOverlayZoom(viewCamera.zoom)
        updateOverlay()
        traffic.update(playing: playing, moving: (session.status?.vehicles ?? 0) > 0)
    }

    private func drawSite(_ ctx: CGContext, camera: Camera, center: CGPoint) {
        siteMark?.draw(in: ctx, metre: camera.zoom) { camera.screen($0, center: center) }
    }

    private func updateOverlay() {
        let playing = session.playing
        // Lanes take their colour under the vehicles. All else lies over them.
        if overlaysLanes != session.overlay?.coversLanes, let lanes = session.overlay?.coversLanes {
            overlaysLanes = lanes
            if lanes { insertSubview(overlay, belowSubview: traffic) } else { insertSubview(overlay, aboveSubview: traffic) }
        }
        overlay.update(playing ? session.overlay : nil, camera: viewCamera, scene: ground.scene, study: session.mapStudy)
    }

    private func updateStudy() {
        guard planner == nil, !bounds.isEmpty else { return }
        let camera = viewCamera, study = session.mapStudy
        // A map that moves by itself takes the reading away.
        if let heldCamera, heldCamera != camera { study.lose() }
        study.changed = { [weak self] in self?.refresh() }
        let ground = camera.ground(center: midpoint)
        study.look(session, view: bounds.applying(ground.inverted()))
        if bubbles.moves == nil {
            bubbles.moves = MapBubbles.Moves(middle: { [weak self] in self.map { ($0.viewCamera.world($0.midpoint, center: $0.midpoint), $0.viewCamera.zoom) } },
                show: { [weak self] in self?.look(at: $0) },
                pan: { [weak self] step in
                    guard let self else { return }
                    let camera = viewCamera
                    look(at: CGPoint(x: camera.x - step.x / camera.zoom, y: camera.y - step.y / camera.zoom))
                })
        }
        bubbles.update(session, ground: ground, zoom: camera.zoom)
    }

    private func look(at point: CGPoint) {
        session.stopFollowing()
        session.camera = Camera(x: point.x, y: point.y, zoom: viewCamera.zoom)
        session.saveCamera()
    }

    // What a still finger can ask about. Letters and buses have a tap instead.
    private func readable() -> (CGPoint, CGFloat)? {
        let camera = viewCamera
        guard let finger = session.mapStudy.hold.point,
              session.letters.hit(finger, camera: camera, center: midpoint) == nil else { return nil }
        let point = camera.world(finger, center: midpoint)
        return session.status?.bus(near: point, zoom: camera.zoom) == true ? nil : (point, camera.zoom)
    }

    required init?(coder: NSCoder) { nil }

    private var midpoint: CGPoint { CGPoint(x: bounds.midX, y: bounds.midY) }

    private func endStroke(cancelled: Bool = true) {
        if cancelled { planner?.draft?.finish(cancelled: true) }
        tap.cancel()
        hold?.cancel()
        finger = nil
        lensSide = nil
        backdrop = nil
        ground.dropLens()
        if cancelled && stroke != nil { session.cancelTouch(navigating: fingers.count > 1) }
        stroke = nil
        redraw()
    }

    // Once a second finger lands, neither finger can lay road until
    // both have lifted. This also covers a pinch with very little motion.
    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        fingers.formUnion(touches)
        session.mapStudy.release()
        if let planner, fingers.count == 1, let first = fingers.first {
            let p = first.location(in: self)
            if let mode = planner.draft?.mode, mode != .pan {
                planner.draft?.begin(viewCamera.world(p, center: midpoint))
            } else {
                tap = IdleTap(p)
            }
            return
        }
        if fingers.count == 1, session.bar == .play || (session.bar == .buses && !session.drawing), !session.loading, let first = fingers.first {
            let p = first.location(in: self)
            tap = IdleTap(p)
            if session.bar == .play {
                heldCamera = viewCamera
                session.mapStudy.press(p, fingers: fingers.count, in: session) { [weak self] in self?.readable() }
            }
            return
        }
        guard fingers.count == 1, session.drawing, !session.loading, let first = fingers.first else {
            endStroke()
            return
        }
        let p = first.location(in: self)
        let input = Stroke(viewCamera.world(p, center: midpoint), zoom: viewCamera.zoom)
        stroke = input
        session.touch(input, ended: false)
        hold = Task { [weak self] in
            do { try await Task.sleep(for: .milliseconds(185)) } catch { return }
            self?.stroke?.placingPin = true
            self?.finger = p
            self?.redraw()
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let first = fingers.first, !session.loading else { return }
        let p = first.location(in: self)
        if let planner, planner.draft?.cursor != nil {
            planner.draft?.move(viewCamera.world(p, center: midpoint))
            return
        }
        if var input = stroke, session.drawing {
            input.move(viewCamera.world(p, center: midpoint))
            stroke = input
            if input.dragged {
                hold?.cancel()
                finger = p
                redraw()
            }
            session.touch(input, ended: false)
            return
        }
        guard !session.drawing || fingers.count > 1 else { return }
        session.mapStudy.drag(to: p)
        let previous = tap.origin ?? first.previousLocation(in: self)
        if tap.accepts(p) { return }
        session.stopFollowing()
        var before = previous
        var after = p
        var scale: CGFloat = 1
        if let second = fingers.dropFirst().first {
            let q = second.location(in: self)
            let old = second.previousLocation(in: self)
            before = CGPoint(x: (previous.x + old.x) / 2, y: (previous.y + old.y) / 2)
            after = CGPoint(x: (p.x + q.x) / 2, y: (p.y + q.y) / 2)
            scale = hypot(q.x - p.x, q.y - p.y) / max(1, hypot(old.x - previous.x, old.y - previous.y))
        }
        var c = viewCamera.zoomed(by: scale, at: before, center: midpoint)
        c.x -= (after.x - before.x) / c.zoom
        c.y -= (after.y - before.y) / c.zoom
        if let planner { planner.camera = c } else { session.camera = c }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        fingers.subtract(touches)
        // A finger that got its reading is no tap.
        if session.mapStudy.release() { tap.cancel() }
        if let planner {
            if fingers.isEmpty, let touch = touches.first {
                let p = touch.location(in: self)
                let point = viewCamera.world(p, center: midpoint)
                if planner.draft?.cursor != nil {
                    planner.draft?.move(point)
                    planner.draft?.finish(cancelled: !bounds.contains(p))
                } else if planner.draft == nil, tap.accepts(p), let hit = planner.report.hit(point) {
                    planner.selected = hit.id
                }
            }
            tap.cancel()
            return
        }
        if fingers.isEmpty, let touch = touches.first, tap.accepts(touch.location(in: self)) {
            tap.cancel()
            let p = touch.location(in: self)
            guard bounds.contains(p), window?.hitTest(touch.location(in: window), with: event) === self
            else { return }
            let camera = viewCamera
            let input = Stroke(camera.world(p, center: midpoint), zoom: camera.zoom)
            if session.bar == .buses { session.buses(.tap(input)); return }
            if session.bar == .play, let mark = session.letters.hit(p, camera: camera, center: midpoint) {
                session.readMark(mark)
                return
            }
            session.inspect(.map(x: Float(input.point.x), y: Float(input.point.y), reach: input.inspectionReach))
            return
        }
        guard var input = stroke, session.drawing, let touch = touches.first else {
            if fingers.isEmpty { session.saveCamera() }
            endStroke()
            return
        }
        let p = touch.location(in: self)
        guard bounds.contains(p), window?.hitTest(touch.location(in: window), with: event) === self
        else {
            endStroke()
            return
        }
        input.move(viewCamera.world(p, center: midpoint))
        endStroke(cancelled: false)
        session.touch(input, ended: true)
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        fingers.subtract(touches)
        session.mapStudy.release()
        endStroke()
    }

    private func drawScene(_ ctx: CGContext) {
        guard let paths = session.map else { return }
        let c = viewCamera
        #if ZOOM_BENCHMARK
        let start = CACurrentMediaTime()
        let cpu = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
        ZoomBenchmark.frame.draws += 1
        defer {
            ZoomBenchmark.frame.cpuMs += Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - cpu) / 1e6
            ZoomBenchmark.frame.drawMs += (CACurrentMediaTime() - start) * 1000
        }
        #endif
        displayedMap = paths
        displayedCamera = c
        displayedSketch = session.sketchedStreet
        displayedBuses = buses
        displayedStudy = session.mapStudy.version
        displayedJunction = pickedJunction
        // The simulation pauses during a stroke. Reuse the full-size map
        // and draw only the changing draft and the small, sharp lens. A pan
        // of the planner has another map each time, so it needs no copy.
        if planner?.draft?.cursor != nil || (finger != nil && session.drawing) {
            if backdrop?.map !== paths || backdrop?.camera != c || backdrop?.size != bounds.size {
                let format = UIGraphicsImageRendererFormat.preferred()
                format.opaque = false
                format.scale = traitCollection.displayScale
                let image = UIGraphicsImageRenderer(size: bounds.size, format: format).image { output in
                    drawMap(output.cgContext, paths: paths, camera: c, center: midpoint)
                }
                backdrop = (paths, c, bounds.size, image)
            }
            backdrop?.image.draw(at: .zero)
        } else {
            backdrop = nil
            drawMap(ctx, paths: paths, camera: c, center: midpoint)
        }
        if let planner {
            planner.draw(in: ctx, bounds: bounds, camera: c)
            return
        }
        if traffic.isHidden && !session.drawing {
            session.overlay?.drawNames(in: ctx, view: bounds, ground: c.ground(center: midpoint))
        }
        if traffic.isHidden && !session.drawing {
            drawAreaPins(paths.townPins, in: ctx, bounds: bounds, camera: c)
        }
        drawTools(ctx, camera: c, center: midpoint)
        if labels.isHidden { drawSite(ctx, camera: c, center: midpoint) }
        if let finger, session.drawing, session.layoutChoice?.interchange != true, session.row == nil {
            var insets = window?.safeAreaInsets ?? safeAreaInsets
            // Leave room for the toolbar, placement feedback and selection filters.
            insets.bottom += session.bar == .clipboard && !session.clipboard.pasting ? 154 : 110
            if session.site?.allowed == true { insets.bottom += max(24, session.placingHeight - 28) }
            let lens = Magnifier(
                finger: finger, bounds: bounds.inset(by: insets),
                avoiding: draftLines(c, finger: finger), previous: lensSide)
            lensSide = lens.side
            let anchor = c.world(finger, center: midpoint)
            ctx.saveGState()
            ctx.addEllipse(in: lens.frame)
            ctx.clip()
            ctx.setFillColor(backgroundColor!.cgColor)
            ctx.fill(lens.frame)
            let zoomed = Camera(x: anchor.x, y: anchor.y, zoom: c.zoom * 1.8)
            drawMap(ctx, paths: paths, camera: zoomed, center: lens.center, inLens: true)
            drawTools(ctx, camera: zoomed, center: lens.center)
            drawSite(ctx, camera: zoomed, center: lens.center)
            ctx.restoreGState()
            ctx.setStrokeColor(UIColor.white.cgColor)
            ctx.setLineWidth(6)
            ctx.strokeEllipse(in: lens.frame)
            ctx.setStrokeColor(ink.cgColor)
            ctx.setLineWidth(2)
            ctx.strokeEllipse(in: lens.frame)
            ctx.setFillColor(ink.cgColor)
            ctx.fillEllipse(in: CGRect(x: lens.center.x - 2, y: lens.center.y - 2, width: 4, height: 4))
        }
    }

    private func draftLines(_ c: Camera, finger: CGPoint) -> [[CGPoint]] {
        func screen(_ p: CGPoint) -> CGPoint {
            CGPoint(x: midpoint.x + (p.x - c.x) * c.zoom, y: midpoint.y + (p.y - c.y) * c.zoom)
        }
        if let site = session.site { return site.sourceLines(from: finger, screen: screen) }
        let paths: [[Float]]
        if let line = session.removalPreview?.line {
            paths = [line]
        } else if let layout = session.layout.preview {
            paths = layout.roads.map(\.points)
        } else if let plan = session.roadPlan {
            paths = plan.roads.map(\.line)
        } else if let draft = session.preview {
            paths = draft.paths.isEmpty ? [draft.line] : draft.paths
        } else {
            return session.start.map { [[screen($0), finger]] } ?? []
        }
        var lines = paths.map { path in
            stride(from: 0, to: path.count, by: 2).map { screen(path.point($0)) }
        }
        if let start = session.drawingStart, let corner = session.corner { lines.append([screen(start), screen(corner), finger]) }
        return lines
    }

    private func transform(_ ctx: CGContext, camera c: Camera, center: CGPoint) {
        ctx.translateBy(x: center.x, y: center.y)
        ctx.scaleBy(x: c.zoom, y: c.zoom)
        ctx.translateBy(x: -c.x, y: -c.y)
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
    }

    private func drawMap(_ ctx: CGContext, paths: MapPaths, camera c: Camera, center: CGPoint,
                         inLens: Bool = false) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        transform(ctx, camera: c, center: center)
        #if ZOOM_BENCHMARK
        let start = CACurrentMediaTime()
        #endif
        // Under everything but the lens, the ground is a view of its own.
        if inLens { ground.draw(in: ctx, zoom: c.zoom) }
        #if ZOOM_BENCHMARK
        ZoomBenchmark.frame.staticMs += (CACurrentMediaTime() - start) * 1000
        #endif
        // The road tools need the lane directions of every highway, and a tap
        // shows those of one.
        if planner == nil {
            ground.directions(in: ctx, zoom: c.zoom, all: session.bar == .street || session.bar == .junction)
        }
        art.landBoundary(ctx, paths: paths, zoom: c.zoom)
        if planner == nil && session.bar == .street {
            art.roadTargets(ctx, paths: paths, mode: session.roadMode, zoom: c.zoom)
        }
        // Paused roads also appear in the lens, beneath tools and vehicles.
        let layer = traffic.isHidden && planner == nil ? session.overlay : nil
        if let layer, layer.coversLanes {
            layer.draw(in: ctx, zoom: c.zoom, decks: ground.scene?.decks ?? [])
        }
        if session.bar == .buses { session.transit.drawRoutes(in: ctx, zoom: c.zoom) }
        if traffic.isHidden {
            drawTraffic(ctx, zoom: c.zoom, blend: 1, alone: false)
            let decks = ground.scene?.decks ?? []
            // With a tool the field follows the finger, so it joins the tools.
            if planner == nil && !session.drawing { session.mapStudy.drawField(in: ctx, decks: decks) }
            if let layer, !layer.coversLanes { layer.draw(in: ctx, zoom: c.zoom, decks: decks) }
            drawOverTraffic(ctx, paths: paths, camera: c, center: center)
        }
    }

    private func drawOverTraffic(_ ctx: CGContext, paths: MapPaths, camera: Camera, center: CGPoint) {
        let zoom = camera.zoom
        JunctionMap.controls(paths.snapshot.signs, in: ctx, zoom: zoom)
        // Over the signs, which would hide the number of a ring.
        if planner == nil {
            session.mapStudy.drawRings(in: ctx, zoom: zoom, ground: camera.ground(center: center), decks: ground.scene?.decks ?? [])
        }
        if session.bar == .buses { session.transit.drawStops(in: ctx, zoom: zoom) }
    }

    // What stays over the traffic while the game plays. It changes only with
    // the camera, the map, the buses and the site that the land sheet marked.
    private func drawLabels(_ ctx: CGContext) {
        guard let paths = session.map else { return }
        let camera = viewCamera
        ctx.saveGState()
        transform(ctx, camera: camera, center: midpoint)
        drawOverTraffic(ctx, paths: paths, camera: camera, center: midpoint)
        drawJunctions(ctx, zoom: camera.zoom)
        ctx.restoreGState()
        if !session.drawing { drawAreaPins(paths.townPins, in: ctx, bounds: bounds, camera: camera) }
        drawSite(ctx, camera: camera, center: midpoint)
    }

    private func drawJunctions(_ ctx: CGContext, zoom: CGFloat) {
        guard session.bar == .junction else { return }
        JunctionMap.targets(session.map?.snapshot.junctions ?? [],
            selected: session.junction.panel?.node ?? session.junction.hover, in: ctx, zoom: zoom)
    }

    private func drawTraffic(_ ctx: CGContext, zoom: CGFloat, blend: CGFloat, alone: Bool) {
        guard let status = session.status else { return }
        // The ground comes first. Its thread also reads the art of both.
        if let scene = ground.scene {
            FlatTraffic(ctx, zoom: zoom).draw(status, scene: scene, life: ground.life, blend: blend, alone: alone)
        }
        // Lamps stand over the roads and the vehicles of every level.
        JunctionMap.controls(status.lamps, in: ctx, zoom: zoom)
        session.inspector.detail?.draw(in: ctx, status: status, zoom: zoom, blend: blend)
    }

    private func drawTools(_ ctx: CGContext, camera c: Camera, center: CGPoint) {
        if let sketch = session.sketchedStreet {
            ctx.saveGState()
            transform(ctx, camera: c, center: center)
            sketch.draw(in: ctx, metre: 1, point: 1 / c.zoom)
            ctx.restoreGState()
        }
        guard session.drawing else { return }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        transform(ctx, camera: c, center: center)
        // While the town runs, the views over this one draw these.
        guard traffic.isHidden else { return }
        session.mapStudy.drawField(in: ctx, decks: ground.scene?.decks ?? [])
        guard session.bar != .buses else { return }
        if session.bar == .removeRoad {
            if let target = session.selection ?? session.plotPreview {
                art.building(ctx, target.plot, zoom: c.zoom, outline: paint(0xf24b44))
            } else {
                (session.removal ?? session.removalPreview)?.draw(in: ctx, zoom: c.zoom)
            }
            return
        }
        if let plan = session.plannedWork, let lane = session.map?.snapshot.laneWidth {
            let art = PlanPainter(ctx, zoom: c.zoom, lane: CGFloat(lane))
            art.draw(session.ramp.problem == nil ? plan : plan.refused(art.art.colours.REFUSED))
            ctx.setLineCap(.round)
        }
        if session.bar == .clipboard {
            session.clipboard.draw(in: ctx, zoom: c.zoom, arrow: { self.art.direction(ctx, $0, zoom: c.zoom) }) {
                self.art.building(ctx, $0, zoom: c.zoom, outline: $1)
            }
            return
        }
        if let draft = session.layout.preview {
            LayoutMap.draw(draft, in: ctx, zoom: c.zoom) { self.art.direction(ctx, $0, zoom: c.zoom) }
            return
        }
        if session.bar == .junction {
            drawJunctions(ctx, zoom: c.zoom)
            return
        }
        session.site?.drawSurroundings(in: ctx, zoom: c.zoom, overField: session.mapStudy.hasField, layer: session.overlay?.layer)
        if let selected = session.selection {
            art.building(
                ctx, selected.plot, zoom: c.zoom,
                outline: paint(session.buildingTool == .remove ? 0xf24b44 : 0xffda4f))
        }
        if let site = session.site, let plot = site.plot {
            let color = paint(site.allowed ? 0x2cc686 : 0xf24b44)
            art.building(ctx, plot, zoom: c.zoom, outline: color)
        }
        if session.bar == .street && session.roadMode != .draw {
            if session.roadMode.ramp {
                for edge in session.map?.snapshot.rampKerbs ?? [] {
                    let points = edge.points
                    art.stroke(ctx, points.path(0, points.count / 2), paint(0x44dbad), 4 / c.zoom)
                    if let arrow = RoadArrow(points, offset: 0, count: points.count / 2) {
                        art.direction(ctx, arrow, zoom: c.zoom)
                    }
                }
                let colour = paint(session.roadRefused ? 0xde4946 : 0xffd84d)
                if let site = session.ramp.site { dot(ctx, site.point, colour, c.zoom) }
                return
            }
            if session.roadMode == .clearTraffic {
                session.brush.draw(in: ctx, zoom: c.zoom)
                return
            }
            let colour = paint(session.roadRefused || session.roadMode.cutting || session.roadMode == .removeLane ? 0xde4946 : 0xffd84d)
            if session.roadMode == .grid && session.roadPlan == nil {
                session.grid.draw(in: ctx, block: session.blockSize, zoom: c.zoom, colour: colour) {
                    self.dot(ctx, $0, colour, c.zoom)
                }
                return
            }
            if session.plannedWork == nil {
                for road in session.roadPlan?.roads ?? [] {
                    ghost(ctx, road.line, width: CGFloat(road.width), oneWay: road.oneWay, colour: colour, zoom: c.zoom)
                }
                session.roadPlan?.drawBuildingEffects(in: ctx, zoom: c.zoom)
            }
            if let pin = session.roadPlan?.anchor ?? session.roadPin {
                pin.highlightKerb(in: ctx, zoom: c.zoom)
                dot(ctx, CGPoint(x: CGFloat(pin.x), y: CGFloat(pin.y)), colour, c.zoom)
            }
            return
        }
        RoadDecks.guides(session.target?.guides ?? session.preview?.guides ?? [], in: ctx, zoom: c.zoom)
        // A plan has marks of its own at the place it would start from.
        if let target = session.target, target.finished == nil || !target.allowed {
            let color = target.allowed ? RoadDecks.color(Int(target.level), ground: paint(0xffd84d)) : paint(0xde4946)
            dot(ctx, CGPoint(x: CGFloat(target.x), y: CGFloat(target.y)), color, c.zoom)
        }
        if let start = session.drawingStart {
            let colour = paint(session.preview?.allowed == false ? 0xde4946 : 0xffd84d)
            if let draft = session.preview, draft.line.count >= 4, let corner = session.corner {
                ctx.saveGState()
                ctx.setLineDash(phase: 0, lengths: [4 / c.zoom, 4 / c.zoom])
                ctx.setLineWidth(1.5 / c.zoom)
                ctx.setStrokeColor(ink.withAlphaComponent(0.65).cgColor)
                ctx.addLines(between: [start, corner, draft.fingerEnd])
                ctx.strokePath()
                ctx.restoreGState()
                dot(ctx, corner, colour, c.zoom)
            }
            if session.options.continuing {
                // Keep the active end distinct from snap targets and refusals.
                let r = 14 / c.zoom
                ctx.saveGState()
                ctx.translateBy(x: start.x, y: start.y)
                ctx.setFillColor(ink.cgColor)
                ctx.fillEllipse(in: CGRect(x: -r, y: -r, width: 2 * r, height: 2 * r))
                ctx.setStrokeColor(paint(0xffd84d).cgColor)
                ctx.setLineWidth(3 / c.zoom)
                ctx.strokeEllipse(in: CGRect(x: -r, y: -r, width: 2 * r, height: 2 * r))
                ctx.strokeLineSegments(between: [
                    CGPoint(x: -r / 2, y: 0), CGPoint(x: r / 2, y: 0),
                    CGPoint(x: 0, y: -r / 2), CGPoint(x: 0, y: r / 2)
                ])
                ctx.restoreGState()
            } else if session.preview?.finished == nil {
                dot(ctx, start, RoadDecks.color(Int(session.preview?.fromLevel ?? session.options.startLevel), ground: colour), c.zoom)
            }
        }
    }

    // The flat look of a road that a tool takes away.
    private func ghost(_ ctx: CGContext, _ points: [Float], width: CGFloat, oneWay: Bool, colour: UIColor, zoom: CGFloat) {
        let path = points.path(0, points.count / 2)
        art.stroke(ctx, path, ink, width + 4)
        art.stroke(ctx, path, colour, width)
        if oneWay, let arrow = RoadArrow(points, offset: 0, count: points.count / 2) {
            art.direction(ctx, arrow, zoom: zoom)
        }
    }

    private func dot(_ ctx: CGContext, _ p: CGPoint, _ colour: UIColor, _ zoom: CGFloat) {
        let r = 9 / zoom
        let circle = CGRect(x: p.x - r, y: p.y - r, width: 2 * r, height: 2 * r)
        ctx.setFillColor(colour.cgColor)
        ctx.fillEllipse(in: circle)
        ctx.setStrokeColor(ink.cgColor)
        ctx.setLineWidth(2 / zoom)
        ctx.strokeEllipse(in: circle)
        ctx.setFillColor(ink.cgColor)
        ctx.fillEllipse(in: circle.insetBy(dx: r * 0.73, dy: r * 0.73))
    }
}
