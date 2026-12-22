#if canImport(UIKit)
import MetalKit
import UIKit

final class OrbitView: MTKView {
    private let session: Session
    private let controls: OrbitControls
    private let planner: AreaPlanner?
    private var drawing: Bool {
        guard let planner else { return session.drawing }
        return planner.draft.map { $0.mode != .pan } ?? false
    }
    private var renderer: OrbitMetal?
    private var buffers: OrbitBuffers?
    private weak var source: MapPaths?
    private var opening = CGRect.null
    private var limits = CGRect.null
    private var build: Task<Void, Never>?
    private var parking = OrbitParking(bays: [:])
    private var vehicles = OrbitVehicle.models.map { _ in [OrbitVehicle]() }
    private var availableBuffers: [MTLBuffer] = []
    private var fingers: [UITouch] = []
    private var gesture: OrbitGesture?
    private var tap = IdleTap()
    private var live: OrbitCamera?
    private var velocity = CGPoint.zero
    private var lastMove = 0.0
    private var single = false
    private var glide: (OrbitGlide, OrbitCamera)?
    private let markup: OrbitMarkup
    private let pins = LetterPins()
    private let bubbles = MapBubbles()
    private var heldCamera: OrbitCamera?
    var siteMark: LandSiteMark? { markup.site }
    private var displayedSheet: CGRect?
    private var displayedSight: JunctionSight?
    private weak var renderedMap: MapPaths?
    private var displayed: (camera: OrbitCamera, status: Status, blend: CGFloat)?
    private var lens: OrbitLens?
    private var edit: OrbitEdit?
    private var hold: Task<Void, Never>?
    private var midpoint: CGPoint { CGPoint(x: bounds.midX, y: bounds.midY) }

    init(session: Session, controls: OrbitControls, planner: AreaPlanner? = nil) {
        self.planner = planner
        self.session = session
        self.controls = controls
        markup = OrbitMarkup(session: session)
        markup.planner = planner
        super.init(frame: .zero, device: MTLCreateSystemDefaultDevice())
        controls.view = self
        isMultipleTouchEnabled = true
        isPaused = true
        enableSetNeedsDisplay = true
        depthStencilPixelFormat = .depth32Float
        if device?.supportsTextureSampleCount(4) == true { sampleCount = 4 }
        #if !targetEnvironment(simulator)
        depthStencilStorageMode = .memoryless
        #endif
        clearColor = MTLClearColor(red: 0.659, green: 0.839, blue: 0.447, alpha: 1)
        backgroundColor = MapArtwork.grass
        addSubview(markup)
        addSubview(bubbles)
        addSubview(pins)
    }

    required init(coder: NSCoder) { fatalError("Use init(session:controls:)") }

    private var camera: OrbitCamera {
        if let live { return live }
        if let planner { return planner.orbitCamera }
        let choice = controls.choice
        if let saved = session.camera, abs(saved.x) < 1e6, abs(saved.y) < 1e6 {
            return OrbitCamera(camera: saved, angle: choice.angle, elevation: choice.elevation)
        }
        var room = bounds.inset(by: safeAreaInsets)
        room.origin.y += 50
        room.size.height = max(1, room.height - 155)
        return OrbitCamera.fitting(opening, in: room, center: midpoint,
                                   angle: choice.angle, elevation: choice.elevation)
    }

    private func viewCamera(blend: CGFloat) -> OrbitCamera {
        var next = camera
        guard planner == nil, live == nil, session.inspector.following, let detail = session.inspector.detail,
              let status = session.status, let map = session.map else { return next }
        let view = OrbitInspection(camera: next, center: midpoint, map: map)
        if let position = view.position(detail, status: status, blend: blend) {
            next.transform(from: position, to: midpoint, center: midpoint, scale: 1, rotation: 0, tilt: 0)
        }
        return next
    }

    // Reveal once per card size. A later pan belongs to the player.
    private func revealSelection(_ map: MapPaths) {
        let inspector = session.inspector
        guard planner == nil, !bounds.isEmpty, displayedSheet != inspector.sheet else { return }
        displayedSheet = inspector.sheet
        guard let frame = inspector.sheet, let detail = inspector.detail, let status = session.status,
              !inspector.following, live == nil else { return }
        let current = camera
        let view = OrbitInspection(camera: current, center: midpoint, map: map)
        if inspector.routeOnly {
            let next = session.showingRoute(current.camera, above: convert(frame, from: nil), center: midpoint,
                                            basis: view.basis)
            return move(to: next, from: current, for: inspector) { $0.routeView = next }
        }
        // A letter is about its pin, wherever its writer is now.
        let point = session.pickedLetter.map { view.roof($0.pin) }
            ?? detail.building.map { view.roof($0.at) }
            ?? view.position(detail, status: status, blend: session.trafficBlend())
            ?? inspector.pickedPoint.map { view.roadPoint($0, frame: detail.frame) }
        guard let point else { return }
        let next = current.revealing(point, above: convert(frame, from: nil), center: midpoint)
        move(to: next.camera, from: current, for: inspector)
    }

    private func revealJunction(_ map: MapPaths) {
        let sight = session.junctionSight
        guard planner == nil, !bounds.isEmpty, displayedSight != sight else { return }
        displayedSight = sight
        guard let sight, live == nil, let site = map.snapshot.junctions.first(where: { $0.node == sight.node }) else { return }
        let current = camera, center = midpoint
        let point = OrbitInspection(camera: current, center: center, map: map).projection
            .point(CGPoint(x: CGFloat(site.x), y: CGFloat(site.y)), level: Double(site.level))
        let next = current.revealing(point, above: convert(sight.sheet, from: nil), center: center).camera
        guard next != current.camera else { return }
        DispatchQueue.main.async { [weak self] in
            guard let self, self.displayedSight == sight, self.midpoint == center, self.fingers.isEmpty,
                  self.camera == current else { return }
            self.session.camera = next
        }
    }

    private func move(to next: Camera, from current: OrbitCamera, for inspector: Inspector,
                      then: @escaping (inout Inspector) -> Void = { _ in }) {
        guard next != current.camera else { return }
        let center = midpoint
        DispatchQueue.main.async { [weak self] in
            guard let self, self.session.inspector.request == inspector.request,
                  self.displayedSheet == inspector.sheet, self.midpoint == center, self.fingers.isEmpty,
                  self.camera == current,
                  !self.session.inspector.following else { return }
            then(&self.session.inspector)
            self.session.camera = next
        }
    }

    func refresh() {
        guard let map = session.map else { return }
        revealSelection(map)
        revealJunction(map)
        if edit?.active == false { endEdit() }
        if drawing && glide != nil {
            // Stop the glide at the visible point before the first pin.
            glide = nil
            DispatchQueue.main.async { [weak self] in
                guard let self, self.fingers.isEmpty else { return }
                self.finishNavigation()
            }
        }
        if source !== map {
            source = map
            let frame = map.openingFrame
            if opening.isNull { opening = frame }
            let tile = map.snapshot.tiles
            let span = CGFloat(tile[3]) * (CGFloat(tile[4]) + 0.5)
            limits = frame.union(CGRect(x: CGFloat(tile[1]) - span, y: CGFloat(tile[2]) - span,
                                        width: 2 * span, height: 2 * span))
            prepare(map)
        }
        updateDrawing()
    }

    // Only the latest snapshot may replace the displayed map. A camera
    // change never schedules mesh generation or waits for the Rust worker.
    private func prepare(_ map: MapPaths) {
        build?.cancel()
        guard let device else {
            DispatchQueue.main.async { [weak self] in self?.controls.failed = true }
            return
        }
        let current = renderer, samples = sampleCount
        build = Task.detached(priority: .userInitiated) { [weak self] in
            guard !Task.isCancelled else { return }
            let metal = current ?? (try? OrbitMetal(device: device, samples: samples))
            let mesh = OrbitMesh(map.snapshot)
            guard !Task.isCancelled else { return }
            let next = OrbitBuffers(mesh, device: device)
            await MainActor.run { [weak self] in
                guard let self, self.source === map, !Task.isCancelled else { return }
                guard let metal, let next else {
                    self.controls.failed = true
                    return
                }
                self.renderer = metal
                self.buffers = next
                self.parking = OrbitParking(bays: mesh.parking)
                self.renderedMap = map
                self.displayed = nil
                self.updateDrawing()
            }
        }
    }

    func stop() {
        endEdit()
        build?.cancel()
        isPaused = true
        source = nil
        if controls.view === self { controls.view = nil }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        updateDrawing()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if markup.frame != bounds {
            markup.frame = bounds
            pins.frame = bounds
            bubbles.frame = bounds
            // The card may have moved before the map did.
            displayedSheet = nil
            displayedSight = nil
            if edit != nil || planner?.draft?.cursor != nil { endEdit() }
        }
        if let map = session.map {
            revealSelection(map)
            revealJunction(map)
        }
        updateMarkup()
        setNeedsDisplay()
    }

    private func updateDrawing() {
        updateMarkup()
        let moving = glide != nil || (session.playing && (session.status?.vehicles ?? 0) > 0)
        let animate = window != nil && buffers != nil && moving
        if animate {
            let process = ProcessInfo.processInfo
            let range = TrafficRefresh.range(maximum: window?.windowScene?.screen.maximumFramesPerSecond ?? 60,
                lowPower: process.isLowPowerModeEnabled, thermal: process.thermalState)
            let fps = Int(range.maximum)
            if preferredFramesPerSecond != fps { preferredFramesPerSecond = fps }
        }
        if isPaused == animate {
            enableSetNeedsDisplay = !animate
            isPaused = !animate
        }
        if !animate { setNeedsDisplay() }
    }

    override func draw(_ rect: CGRect) {
        if let (motion, base) = glide {
            let now = CACurrentMediaTime()
            var next = base
            next.transform(from: .zero, to: motion.offset(at: now), center: midpoint,
                           scale: 1, rotation: 0, tilt: 0)
            live = bounded(next)
            if motion.finished(at: now) { finishNavigation() }
        }
        let blend = session.trafficBlend()
        let current = viewCamera(blend: blend)
        if glide != nil || session.inspector.detail?.canFollow == true {
            updateMarkup(camera: current, blend: blend)
        }
        render(in: self, camera: current, blend: blend)
    }

    func render(in view: MTKView, camera: OrbitCamera, blend: CGFloat = 1) {
        guard let renderer, let buffers, !view.bounds.isEmpty, view.window != nil else { return }
        guard let command = renderer.queue.makeCommandBuffer() else { return }
        let uniforms = OrbitUniforms(camera, size: view.bounds.size)
        if let status = session.status {
            status.orbitVehicles(blend: blend, visible: uniforms, into: &vehicles)
            parking.update(status.parked, tick: status.tick)
            for car in parking.cars where uniforms.visible(car.pose) { vehicles[0].append(car) }
        } else {
            for i in vehicles.indices { vehicles[i].removeAll(keepingCapacity: true) }
        }
        guard let pass = view.currentRenderPassDescriptor, let drawable = view.currentDrawable,
              let encoder = command.makeRenderCommandEncoder(descriptor: pass) else { return }
        let cars = vehicleBuffer(for: command)
        renderer.encode(encoder, camera: uniforms, map: buffers, cars: cars, counts: vehicles.map(\.count))
        command.present(drawable)
        command.commit()
        if view === self, let status = session.status { displayed = (camera, status, blend) }
    }

    // A buffer can be written again only after Metal finishes reading it.
    private func vehicleBuffer(for command: MTLCommandBuffer) -> MTLBuffer? {
        let bytes = vehicles.reduce(0) { $0 + $1.count } * MemoryLayout<OrbitVehicle>.stride
        guard bytes > 0 else { return nil }
        var buffer = availableBuffers.popLast()
        if (buffer?.length ?? 0) < bytes {
            buffer = command.device.makeBuffer(length: max(4096, bytes * 2), options: .storageModeShared)
        }
        guard let buffer else { return nil }
        var destination = buffer.contents()
        for group in vehicles where !group.isEmpty {
            group.withUnsafeBytes { bytes in
                destination.copyMemory(from: bytes.baseAddress!, byteCount: bytes.count)
                destination += bytes.count
            }
        }
        command.addCompletedHandler { [weak self] _ in
            DispatchQueue.main.async { [weak self] in
                guard let self, self.availableBuffers.count < 3 else { return }
                self.availableBuffers.append(buffer)
            }
        }
        return buffer
    }

    private func bounded(_ view: OrbitCamera) -> OrbitCamera {
        var next = view
        next.camera.x = min(limits.maxX, max(limits.minX, next.camera.x))
        next.camera.y = min(limits.maxY, max(limits.minY, next.camera.y))
        return next
    }

    func fit() {
        session.stopFollowing()
        finishNavigation()
        session.camera = nil
        session.saveCamera()
        updateDrawing()
    }

    func adjust(scale: Double = 1, rotation: Double = 0, tilt: Double = 0, pan: CGPoint = .zero) {
        var next = viewCamera(blend: session.trafficBlend())
        session.stopFollowing()
        let target = CGPoint(x: midpoint.x + pan.x, y: midpoint.y + pan.y)
        next.transform(from: midpoint, to: target, center: midpoint, scale: scale, rotation: rotation, tilt: tilt)
        live = bounded(next)
        finishNavigation()
    }

    func finishNavigation(keepFit: Bool = true) {
        endEdit()
        fingers.removeAll()
        single = false
        tap.cancel()
        gesture = nil
        glide = nil
        if let next = live ?? (keepFit ? nil : camera), !session.loading {
            if let planner {
                planner.orbitCamera = next
            } else {
                session.camera = next.camera
                session.saveCamera()
                controls.remember(OrbitChoice(enabled: true, angle: next.angle, elevation: next.elevation))
            }
        }
        live = nil
        updateDrawing()
    }

    private func rebase() {
        guard let first = fingers.first else { return }
        let p = first.location(in: self)
        tap = single && fingers.count == 1 ? IdleTap(p) : IdleTap()
        gesture = OrbitGesture(first: p, second: fingers.dropFirst().first?.location(in: self),
                               camera: viewCamera(blend: session.trafficBlend()), allowsTilt: !drawing)
        velocity = .zero
        lastMove = first.timestamp
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        if glide != nil { finishNavigation() }
        fingers.append(contentsOf: touches)
        single = fingers.count == 1
        session.mapStudy.release()
        if single, drawing, let first = fingers.first {
            tap.cancel()
            let point = first.location(in: self)
            guard buffers != nil else { return }
            if let planner {
                planner.draft?.begin(camera.world(point, center: midpoint))
                return
            }
            guard let contact = OrbitEdit(session: session, camera: camera, center: midpoint, screen: point)
            else { return }
            edit = contact
            hold = Task { [weak self] in
                do { try await Task.sleep(for: .milliseconds(185)) } catch { return }
                guard self?.edit === contact else { return }
                contact.hold(at: point)
                self?.updateMarkup()
            }
            return
        }
        endEdit()
        rebase()
        if planner == nil, session.bar == .play, let first = fingers.first {
            heldCamera = viewCamera(blend: session.trafficBlend())
            session.mapStudy.press(first.location(in: self), fingers: fingers.count, in: session) { [weak self] in
                self.flatMap { $0.readable($0.session.mapStudy.hold.point) }
            }
        }
    }

    // What a still finger can ask about, as on the flat map.
    private func readable(_ finger: CGPoint?) -> (CGPoint, CGFloat)? {
        guard let finger, let map = session.map, renderedMap === map, let displayed else { return nil }
        let view = OrbitInspection(camera: displayed.camera, center: midpoint, map: map)
        guard session.letters.hit(finger, project: { view.roof($0.point) }) == nil else { return nil }
        let zoom = displayed.camera.camera.zoom
        switch view.pick(finger, status: displayed.status, blend: displayed.blend) {
        case .vehicle(.bus): return nil
        case .building(let x, let y), .road(_, let x, let y): return (CGPoint(x: CGFloat(x), y: CGFloat(y)), zoom)
        default: return (displayed.camera.world(finger, center: midpoint), zoom)
        }
    }

    private func updateStudy(_ inspection: OrbitInspection) {
        let study = session.mapStudy, view = inspection.camera
        if let heldCamera, heldCamera != view { study.lose() }
        study.changed = { [weak self] in self?.updateMarkup() }
        let ground = OrbitHighway.ground(camera: view, center: midpoint)
        // A very flat view reaches far away, where a field would be coarse.
        study.look(session, view: bounds.applying(ground.inverted()))
        if bubbles.moves == nil {
            bubbles.moves = MapBubbles.Moves(middle: { [weak self] in self.flatMap { $0.readable($0.midpoint) } },
                show: { [weak self] point in
                    guard let self else { return }
                    var next = viewCamera(blend: session.trafficBlend())
                    next.camera.x = point.x
                    next.camera.y = point.y
                    session.stopFollowing()
                    live = bounded(next)
                    finishNavigation()
                },
                pan: { [weak self] in self?.adjust(pan: $0) })
        }
        bubbles.update(session, ground: ground, zoom: view.camera.zoom, lift: inspection.levelOffset)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let first = fingers.first else { return }
        let p = first.location(in: self)
        if let planner, planner.draft?.cursor != nil {
            planner.draft?.move(camera.world(p, center: midpoint))
            return
        }
        if let edit {
            edit.update(p, ended: false)
            updateMarkup()
            return
        }
        session.mapStudy.drag(to: p)
        guard var gesture, !drawing || fingers.count > 1 else { return }
        if tap.accepts(p) { return }
        let next = gesture.update(first: p, second: fingers.dropFirst().first?.location(in: self), center: midpoint)
        self.gesture = gesture
        guard next != gesture.camera || live != nil else { return }
        if planner == nil { session.stopFollowing() }
        if single {
            let previous = first.previousLocation(in: self)
            let dt = max(1 / 240.0, first.timestamp - lastMove)
            let dx = p.x - previous.x, dy = p.y - previous.y
            let time = max(dt, hypot(dx, dy) / 1800)
            velocity = CGPoint(x: dx / time, y: dy / time)
            lastMove = first.timestamp
        }
        live = bounded(next)
        updateMarkup()
        setNeedsDisplay()
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard fingers.contains(where: touches.contains) else { return }
        fingers.removeAll { touches.contains($0) }
        if session.mapStudy.release() { tap.cancel() }
        guard fingers.isEmpty else { rebase(); return }
        guard let touch = touches.first else { finishNavigation(); return }
        let point = touch.location(in: self)
        let inside = bounds.contains(point) && window?.hitTest(touch.location(in: window), with: event) === self
        if let edit {
            if inside { edit.update(point, ended: true) }
            endEdit()
            return
        }
        if let planner, planner.draft?.cursor != nil {
            if inside { planner.draft?.move(camera.world(point, center: midpoint)) }
            planner.draft?.finish(cancelled: !inside)
            return
        }
        if single, inside, buffers != nil, tap.accepts(point) {
            if let planner {
                if planner.draft == nil, let area = planner.report.hit(camera.world(point, center: midpoint)) {
                    planner.selected = area.id
                }
            } else if session.bar == .buses, !drawing, let map = session.map {
                let input = OrbitRoadInput(camera: camera, center: midpoint, map: map,
                                           options: RoadOptions(assisted: false), paired: false)
                session.touch(input.begin(point), ended: true)
            } else if session.bar == .play {
                inspect(at: point)
            }
        }
        if planner == nil, !drawing, single, let live, buffers != nil, touch.timestamp - lastMove < 0.08,
           hypot(velocity.x, velocity.y) > 200, !UIAccessibility.isReduceMotionEnabled {
            glide = (OrbitGlide(velocity: velocity, start: CACurrentMediaTime()), live)
            updateDrawing()
        } else {
            finishNavigation()
        }
    }

    private func inspect(at point: CGPoint) {
        guard let map = session.map, renderedMap === map, let displayed else { return }
        let view = OrbitInspection(camera: displayed.camera, center: midpoint, map: map)
        if let mark = session.letters.hit(point, project: { view.roof($0.point) }) {
            session.readMark(mark)
            return
        }
        let pick = view.pick(point, status: displayed.status, blend: displayed.blend)
        if pick == .clear {
            session.dismissInspection()
        } else {
            session.inspect(pick)
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        session.mapStudy.release()
        finishNavigation()
    }

    private func endEdit() {
        if let planner, planner.draft?.cursor != nil { planner.draft?.finish(cancelled: true) }
        guard let edit else { return }
        hold?.cancel()
        hold = nil
        self.edit = nil
        edit.cancel()
        lens?.hide()
    }

    private func updateMarkup() {
        let blend = session.trafficBlend()
        updateMarkup(camera: viewCamera(blend: blend), blend: blend)
    }

    private func updateMarkup(camera view: OrbitCamera, blend: CGFloat) {
        pins.isHidden = planner != nil || session.bar != .play
        if planner == nil, let map = session.map {
            let inspection = OrbitInspection(camera: view, center: midpoint, map: map)
            session.updateOverlayZoom(view.camera.zoom, basis: inspection.basis, lift: inspection.levelOffset)
            updateStudy(inspection)
            if !pins.isHidden { pins.update(session) { inspection.roof($0.point) } }
        }
        let site = planner == nil ? session.landSite : nil
        if markup.site?.site != site { markup.site = site.map(LandSiteMark.init) }
        let controlsVisible = view.camera.zoom >= 0.85
            && (session.map?.snapshot.signs.isEmpty == false || session.status?.lamps.isEmpty == false)
        markup.isHidden = planner == nil && session.orbitTool == nil && session.map?.townPins.isEmpty != false
            && !controlsVisible && session.overlay == nil && session.inspector.detail == nil
            && session.sketchedStreet == nil && siteMark == nil && session.mapStudy.rings.isEmpty && session.mapStudy.field == nil
        bubbles.mark(planner?.marks ?? session.mapMarks, ground: OrbitHighway.ground(camera: view, center: midpoint))
        guard !markup.isHidden else { return }
        markup.display(view, blend: blend)
        guard let finger = edit?.finger, session.layoutChoice?.interchange != true, session.row == nil else { return }
        if lens == nil {
            let lens = OrbitLens(owner: self, session: session)
            addSubview(lens)
            self.lens = lens
        }
        let lines = session.site?.sourceLines(from: finger) { view.project($0, center: midpoint) }
            ?? session.drawingStart.map {
            [[view.project($0, height: Double(session.options.startLevel) *
                Double(session.map?.snapshot.orbit?.levelHeight ?? 0), center: midpoint), finger]]
        } ?? []
        lens?.display(view, at: finger, avoiding: lines)
    }
}
#endif
