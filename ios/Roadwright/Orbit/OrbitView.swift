#if ORBIT_EXPLORATION && canImport(UIKit)
import MetalKit
import UIKit

final class OrbitView: MTKView {
    private let session: Session
    private let controls: OrbitControls
    private var renderer: OrbitMetal?
    private var buffers: OrbitBuffers?
    private weak var source: MapPaths?
    private var opening = CGRect.null
    private var limits = CGRect.null
    private var build: Task<Void, Never>?
    private var vehicles: [OrbitVehicle] = []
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
    private var lens: OrbitLens?
    private var edit: OrbitEdit?
    private var hold: Task<Void, Never>?
    private var midpoint: CGPoint { CGPoint(x: bounds.midX, y: bounds.midY) }

    init(session: Session, controls: OrbitControls) {
        self.session = session
        self.controls = controls
        markup = OrbitMarkup(session: session)
        super.init(frame: .zero, device: MTLCreateSystemDefaultDevice())
        controls.view = self
        isMultipleTouchEnabled = true
        isPaused = true
        enableSetNeedsDisplay = true
        depthStencilPixelFormat = .depth32Float
        clearColor = MTLClearColor(red: 0.659, green: 0.839, blue: 0.447, alpha: 1)
        backgroundColor = MapArtwork.grass
        addSubview(markup)
    }

    required init(coder: NSCoder) { fatalError("Use init(session:controls:)") }

    private var camera: OrbitCamera {
        if let live { return live }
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

    func refresh() {
        guard let map = session.map else { return }
        if edit?.active == false { endEdit() }
        if session.drawing && glide != nil {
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
        let current = renderer
        build = Task.detached(priority: .userInitiated) { [weak self] in
            guard !Task.isCancelled else { return }
            let metal = current ?? (try? OrbitMetal(device: device))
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
            if edit != nil { endEdit() }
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
        render(in: self, camera: camera)
    }

    func render(in view: MTKView, camera: OrbitCamera) {
        guard let renderer, let buffers, !view.bounds.isEmpty, view.window != nil else { return }
        guard let command = renderer.queue.makeCommandBuffer() else { return }
        let uniforms = OrbitUniforms(camera, size: view.bounds.size)
        if let status = session.status {
            status.orbitVehicles(blend: session.trafficBlend(), visible: uniforms, into: &vehicles)
        } else {
            vehicles.removeAll(keepingCapacity: true)
        }
        guard let pass = view.currentRenderPassDescriptor, let drawable = view.currentDrawable,
              let encoder = command.makeRenderCommandEncoder(descriptor: pass) else { return }
        let cars = vehicleBuffer(for: command)
        renderer.encode(encoder, camera: uniforms, map: buffers, cars: cars, count: vehicles.count)
        command.present(drawable)
        command.commit()
    }

    // A buffer can be written again only after Metal finishes reading it.
    private func vehicleBuffer(for command: MTLCommandBuffer) -> MTLBuffer? {
        guard !vehicles.isEmpty else { return nil }
        let bytes = vehicles.count * MemoryLayout<OrbitVehicle>.stride
        var buffer = availableBuffers.popLast()
        if (buffer?.length ?? 0) < bytes {
            buffer = command.device.makeBuffer(length: max(4096, bytes * 2), options: .storageModeShared)
        }
        guard let buffer else { return nil }
        vehicles.withUnsafeBytes { buffer.contents().copyMemory(from: $0.baseAddress!, byteCount: bytes) }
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
        finishNavigation()
        session.camera = nil
        session.saveCamera()
        updateDrawing()
    }

    func adjust(scale: Double = 1, rotation: Double = 0, tilt: Double = 0, pan: CGPoint = .zero) {
        var next = camera
        let target = CGPoint(x: midpoint.x + pan.x, y: midpoint.y + pan.y)
        next.transform(from: midpoint, to: target, center: midpoint, scale: scale, rotation: rotation, tilt: tilt)
        live = bounded(next)
        finishNavigation()
    }

    func finishNavigation(keepFit: Bool = true) {
        endEdit()
        fingers.removeAll()
        gesture = nil
        glide = nil
        if let next = live ?? (keepFit ? nil : camera), !session.loading {
            session.camera = next.camera
            session.saveCamera()
            controls.remember(OrbitChoice(enabled: true, angle: next.angle, elevation: next.elevation))
        }
        live = nil
        updateDrawing()
    }

    private func rebase() {
        guard let first = fingers.first else { return }
        let p = first.location(in: self)
        tap = fingers.count == 1 ? IdleTap(p) : IdleTap()
        gesture = OrbitGesture(first: p, second: fingers.dropFirst().first?.location(in: self),
                               camera: camera, allowsTilt: !session.drawing)
        velocity = .zero
        lastMove = first.timestamp
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        if glide != nil { finishNavigation() }
        fingers.append(contentsOf: touches)
        single = fingers.count == 1
        if single, session.drawing, let first = fingers.first {
            let point = first.location(in: self)
            guard buffers != nil,
                  let contact = OrbitEdit(session: session, camera: camera, center: midpoint, screen: point)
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
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let first = fingers.first else { return }
        let p = first.location(in: self)
        if let edit {
            edit.update(p, ended: false)
            updateMarkup()
            return
        }
        guard var gesture, !session.drawing || fingers.count > 1 else { return }
        if tap.accepts(p) { return }
        let next = gesture.update(first: p, second: fingers.dropFirst().first?.location(in: self), center: midpoint)
        self.gesture = gesture
        guard next != camera else { return }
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
        fingers.removeAll { touches.contains($0) }
        guard fingers.isEmpty else { rebase(); return }
        if let edit, let touch = touches.first {
            let point = touch.location(in: self)
            if bounds.contains(point), window?.hitTest(touch.location(in: window), with: event) === self {
                edit.update(point, ended: true)
            }
            endEdit()
            return
        }
        if !session.drawing, single, let live, buffers != nil, let touch = touches.first, touch.timestamp - lastMove < 0.08,
           hypot(velocity.x, velocity.y) > 200, !UIAccessibility.isReduceMotionEnabled {
            glide = (OrbitGlide(velocity: velocity, start: CACurrentMediaTime()), live)
            updateDrawing()
        } else {
            finishNavigation()
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        finishNavigation()
    }

    private func endEdit() {
        guard let edit else { return }
        hold?.cancel()
        hold = nil
        self.edit = nil
        edit.cancel()
        lens?.hide()
    }

    private func updateMarkup() {
        markup.isHidden = session.orbitTool == nil
        guard !markup.isHidden else { return }
        let view = camera
        markup.display(view)
        guard let finger = edit?.finger, session.layoutChoice?.interchange != true else { return }
        if lens == nil {
            let lens = OrbitLens(owner: self, session: session)
            addSubview(lens)
            self.lens = lens
        }
        let lines = session.drawingStart.map {
            [[view.project($0, height: Double(session.options.startLevel) *
                Double(session.map?.snapshot.orbit?.levelHeight ?? 0), center: midpoint), finger]]
        } ?? []
        lens?.display(view, at: finger, avoiding: lines)
    }
}
#endif
