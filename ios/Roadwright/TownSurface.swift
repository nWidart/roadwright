import SwiftUI

struct TownSurface: UIViewRepresentable {
    @ObservedObject var session: Session

    func makeUIView(context: Context) -> MapView { MapView(session) }
    func updateUIView(_ view: MapView, context: Context) { view.refresh() }
}

func paint(_ rgb: Int) -> UIColor {
    UIColor(
        red: CGFloat(rgb >> 16) / 255, green: CGFloat(rgb >> 8 & 255) / 255,
        blue: CGFloat(rgb & 255) / 255, alpha: 1)
}

private let water = paint(0x74c7ec)

func roadSurface(_ kmh: Int) -> UIColor {
    switch kmh {
    case 120...: paint(0x69778f)
    case 90...: paint(0xb3b0a4)
    case 70...: paint(0xefbb78)
    case 50...: paint(0xffe9a8)
    default: paint(0xfbf7ec)
    }
}

final class MapView: UIView {
    private let ink = paint(0x2b3350)
    private let session: Session
    var planner: AreaPlanner?
    private let overlay = OverlayView()
    private let traffic = TrafficView()
    private weak var displayedMap: MapPaths?
    private var displayedCamera: Camera?
    private let busColor = paint(0xffd84d).cgColor
    private let carColor = paint(0xf2695c).cgColor
    private var finger: CGPoint?
    private var lensSide: Magnifier.Side?
    private var backdrop: (map: MapPaths, camera: Camera, size: CGSize, image: UIImage)?
    private var fingers = Set<UITouch>()
    private var tap = IdleTap()
    private var stroke: Stroke?
    private var hold: Task<Void, Never>?
    private var viewCamera: Camera {
        if let c = planner?.camera ?? session.camera, abs(c.x) < 1e6, abs(c.y) < 1e6 {
            return Camera(x: c.x, y: c.y, zoom: max(0.03, min(8, c.zoom)))
        }
        let tile = session.map?.snapshot.tiles ?? [0, 0, 0, 1040]
        return Camera(
            x: Double(tile[1]), y: Double(tile[2]),
            zoom: max(0.03, min(bounds.width, bounds.height) / Double(tile[3])))
    }

    init(_ session: Session) {
        self.session = session
        super.init(frame: .zero)
        backgroundColor = paint(0xa8d672)
        contentMode = .redraw
        isMultipleTouchEnabled = true
        traffic.isOpaque = false
        traffic.isUserInteractionEnabled = false
        traffic.isHidden = true
        traffic.contentMode = .redraw
        traffic.render = { [weak self] ctx in
            guard let self else { return }
            let camera = viewCamera
            transform(ctx, camera: camera, center: midpoint)
            drawTraffic(ctx, zoom: camera.zoom, blend: self.session.trafficBlend())
        }
        addSubview(overlay)
        addSubview(traffic)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        overlay.frame = bounds
        traffic.frame = bounds
        refresh()
    }

    func refresh() {
        let playing = session.playing && !session.drawing
        // On pause, draw the exact pose in the map again so the editing
        // tools and magnifier can draw on top of it.
        if !playing || traffic.isHidden || displayedMap !== session.map || displayedCamera != viewCamera {
            setNeedsDisplay()
        }
        session.updateOverlayZoom(viewCamera.zoom)
        overlay.update(playing ? session.overlay : nil, camera: viewCamera)
        traffic.update(playing: playing, moving: (session.status?.vehicles ?? 0) > 0)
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
        if cancelled && stroke != nil { session.cancelTouch() }
        stroke = nil
        setNeedsDisplay()
    }

    // Once a second finger lands, neither finger can lay road until
    // both have lifted. This also covers a pinch with very little motion.
    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        fingers.formUnion(touches)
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
            tap = IdleTap(first.location(in: self))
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
            self?.finger = p
            self?.setNeedsDisplay()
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
                setNeedsDisplay()
            }
            session.touch(input, ended: false)
            return
        }
        guard !session.drawing || fingers.count > 1 else { return }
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
            session.inspect(.map(x: Float(input.point.x), y: Float(input.point.y), reach: input.reach))
            return
        }
        guard var input = stroke, session.drawing, let touch = touches.first else {
            if fingers.isEmpty { session.save() }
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
        endStroke()
    }

    override func draw(_ rect: CGRect) {
        guard let paths = session.map, let ctx = UIGraphicsGetCurrentContext() else { return }
        let c = viewCamera
        displayedMap = paths
        displayedCamera = c
        // The simulation pauses during a stroke. Reuse the full-size map
        // and draw only the changing draft and the small, sharp lens.
        if planner != nil || (finger != nil && session.drawing) {
            if backdrop?.map !== paths || backdrop?.camera != c || backdrop?.size != bounds.size {
                let format = UIGraphicsImageRendererFormat.preferred()
                format.opaque = true
                format.scale = contentScaleFactor
                let image = UIGraphicsImageRenderer(size: bounds.size, format: format).image { output in
                    backgroundColor!.setFill()
                    output.fill(bounds)
                    drawMap(output.cgContext, paths: paths, camera: c, center: midpoint)
                }
                backdrop = (paths, c, bounds.size, image)
            }
            backdrop?.image.draw(at: .zero)
        } else {
            drawMap(ctx, paths: paths, camera: c, center: midpoint)
        }
        if let planner {
            planner.draw(in: ctx, bounds: bounds, camera: c)
            return
        }
        if !session.drawing {
            drawAreaPins(paths.townPins, in: ctx, bounds: bounds, camera: c)
        }
        drawTools(ctx, camera: c, center: midpoint)
        if let finger, session.drawing, session.layoutChoice?.interchange != true {
            var insets = window?.safeAreaInsets ?? safeAreaInsets
            insets.bottom += 110 // Leave room for the tool bar and placement feedback.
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
            drawMap(ctx, paths: paths, camera: zoomed, center: lens.center)
            drawTools(ctx, camera: zoomed, center: lens.center)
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
        let paths: [[Float]]
        if let line = session.removalPreview?.line {
            paths = [line]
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
        if let start = session.start, let corner = session.corner { lines.append([screen(start), screen(corner), finger]) }
        return lines
    }

    private func transform(_ ctx: CGContext, camera c: Camera, center: CGPoint) {
        ctx.translateBy(x: center.x, y: center.y)
        ctx.scaleBy(x: c.zoom, y: c.zoom)
        ctx.translateBy(x: -c.x, y: -c.y)
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
    }

    private func drawMap(_ ctx: CGContext, paths: MapPaths, camera c: Camera, center: CGPoint) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        transform(ctx, camera: c, center: center)
        let map = paths.snapshot
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -20, dy: -20)
        // The terrain includes trees under the river. Paint the banks
        // and water after the canopy to keep the crossing clear.
        ctx.setFillColor(paint(0x73c44b).cgColor)
        for (kind, _, path) in paths.terrain where kind == 3 {
            ctx.addPath(path)
            ctx.fillPath()
        }
        for i in stride(from: 0, to: map.trees.count, by: 3) {
            let p = map.trees.point(i)
            guard visible.contains(p) else { continue }
            let r = CGFloat(map.trees[i + 2])
            let crown = CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2)
            ctx.setFillColor(paint(0x438852).cgColor)
            ctx.fillEllipse(in: crown.offsetBy(dx: 1, dy: 2))
            ctx.setFillColor(paint(i.isMultiple(of: 2) ? 0x5fb04e : 0x72bf5a).cgColor)
            ctx.fillEllipse(in: crown)
        }
        for (kind, width, path) in paths.terrain where kind != 3 {
            if kind == 2 {
                stroke(ctx, path, paint(0xf3e3a6), width + 10)
                stroke(ctx, path, paint(0x3f93c4), width + 2)
                stroke(ctx, path, water, width)
            } else {
                ctx.setFillColor((kind == 1 ? paint(0xa3a8bc) : water).cgColor)
                ctx.addPath(path)
                ctx.fillPath()
            }
        }
        if map.tiles[0] == 1 {
            let size = CGFloat(map.tiles[3])
            let region = CGMutablePath()
            region.addRect(visible)
            for i in stride(from: 0, to: map.unlocked.count, by: 2) {
                let x = CGFloat(map.tiles[1]) + size * CGFloat(map.unlocked[i])
                let y = CGFloat(map.tiles[2]) + size * CGFloat(map.unlocked[i + 1])
                region.addRect(CGRect(x: x - size / 2, y: y - size / 2, width: size, height: size))
            }
            ctx.setFillColor(ink.withAlphaComponent(0.18).cgColor)
            ctx.addPath(region)
            ctx.fillPath(using: .evenOdd)
        }
        for (level, deck) in paths.decks.enumerated() where !deck.roads.isEmpty {
            if level > 0 {
                for index in deck.roads {
                    let road = paths.roads[index]
                    RoadDecks.shadow(ctx, path: road.path, width: road.width, level: level)
                }
            }
            for outline in [true, false] {
                for index in deck.roads {
                    let (speed, width, path) = paths.roads[index]
                    let ground = roadSurface(Int((speed * 3.6).rounded()))
                    let from = Int(map.levels[2 * index]), to = Int(map.levels[2 * index + 1])
                    if !outline && from != to {
                        RoadDecks.ramp(ctx, path: path, width: width, from: from, to: to, ground: ground)
                    } else {
                        let color = RoadDecks.color(level, ground: ground)
                        stroke(ctx, path, outline ? ink : color, width + (outline ? 3 : 0))
                    }
                }
            }
            guard c.zoom >= 0.65 else { continue }
            ctx.saveGState()
            ctx.setLineCap(.butt)
            for index in deck.markings {
                let (kind, speed, path) = paths.markings[index]
                if kind == 7 || kind == 8 {
                    ctx.setLineDash(phase: 0, lengths: kind == 7 ? [4, 2] : [])
                    stroke(ctx, path, BusLaneMark.blue, kind == 7 ? max(0.55, 1.2 / c.zoom) : 0.32)
                    continue
                }
                let colour = speed > 30 ? UIColor.white : ink
                ctx.setLineDash(phase: 0, lengths: kind == 2 ? [2, 3] : kind == 0 ? [4, 3] : [])
                stroke(ctx, path, colour.withAlphaComponent(0.52), max(0.28, 0.75 / c.zoom))
            }
            ctx.restoreGState()
            for index in deck.arrows where visible.contains(paths.directions[index].point) {
                direction(ctx, paths.directions[index], zoom: c.zoom)
            }
        }
        let buildings = map.buildings
        for i in stride(from: 0, to: buildings.count, by: 6) {
            let p = buildings.point(i)
            guard visible.insetBy(dx: -100, dy: -100).contains(p) else { continue }
            let plot = Plot(
                x: buildings[i], y: buildings[i + 1], facing: buildings[i + 2],
                width: buildings[i + 4], depth: buildings[i + 5], model: UInt32(buildings[i + 3]))
            building(ctx, plot, zoom: c.zoom)
        }
        // Paused roads also appear in the lens, beneath tools and vehicles.
        if traffic.isHidden && planner == nil { session.overlay?.draw(in: ctx, zoom: c.zoom) }
        JunctionMap.controls(map.signs, in: ctx, zoom: c.zoom)
        if session.bar == .buses { session.transit.draw(in: ctx, zoom: c.zoom) }
        if traffic.isHidden { drawTraffic(ctx, zoom: c.zoom, blend: 1) }
    }

    private func drawTraffic(_ ctx: CGContext, zoom: CGFloat, blend: CGFloat) {
        guard let status = session.status else { return }
        JunctionMap.controls(status.lamps, in: ctx, zoom: zoom)
        status.drawVehicles(in: ctx, blend: blend, carColor: carColor, busColor: busColor, ink: ink.cgColor)
        session.inspector.detail?.draw(in: ctx, status: status, zoom: zoom, blend: blend)
    }

    private func drawTools(_ ctx: CGContext, camera c: Camera, center: CGPoint) {
        guard session.drawing, session.bar != .buses else { return }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        transform(ctx, camera: c, center: center)
        if session.bar == .removeRoad {
            (session.removal ?? session.removalPreview)?.draw(in: ctx, zoom: c.zoom)
            return
        }
        if let draft = session.layout.preview {
            LayoutMap.draw(draft, in: ctx, zoom: c.zoom) { self.direction(ctx, $0, zoom: c.zoom) }
            return
        }
        if session.bar == .junction {
            JunctionMap.targets(session.map?.snapshot.junctions ?? [],
                selected: session.junction.panel?.node ?? session.junction.hover, in: ctx, zoom: c.zoom)
            return
        }
        if let selected = session.selection {
            building(
                ctx, selected.plot, zoom: c.zoom,
                outline: paint(session.buildingTool == .remove ? 0xf24b44 : 0xffda4f))
        }
        if let site = session.site, let plot = site.plot {
            let color = paint(site.allowed ? 0x2cc686 : 0xf24b44)
            let reach = CGFloat(site.reach)
            if reach > 0 {
                let area = CGRect(
                    x: CGFloat(plot.x) - reach, y: CGFloat(plot.y) - reach, width: 2 * reach, height: 2 * reach)
                ctx.setFillColor(color.withAlphaComponent(0.12).cgColor)
                ctx.fillEllipse(in: area)
                ctx.setLineWidth(1.5 / c.zoom)
                ctx.setStrokeColor(ink.withAlphaComponent(0.6).cgColor)
                ctx.strokeEllipse(in: area)
            }
            building(ctx, plot, zoom: c.zoom, outline: color)
        }
        if session.bar == .street && session.roadMode != .draw {
            if session.roadMode == .clearTraffic {
                session.brush.draw(in: ctx, zoom: c.zoom)
                return
            }
            let colour = paint(session.roadRefused ? 0xde4946 : 0xffd84d)
            if session.roadMode == .grid && session.roadPlan == nil {
                session.grid.draw(in: ctx, block: session.blockSize, zoom: c.zoom, colour: colour) {
                    self.dot(ctx, $0, colour, c.zoom)
                }
                return
            }
            for road in session.roadPlan?.roads ?? [] {
                ghost(ctx, road.line, width: CGFloat(road.width), oneWay: road.oneWay, colour: colour, zoom: c.zoom)
            }
            if let pin = session.roadPlan?.anchor ?? session.roadPin {
                dot(ctx, CGPoint(x: CGFloat(pin.x), y: CGFloat(pin.y)), colour, c.zoom)
            }
            return
        }
        RoadDecks.guides(session.target?.guides ?? session.preview?.guides ?? [], in: ctx, zoom: c.zoom)
        if let target = session.target {
            let point = CGPoint(x: CGFloat(target.x), y: CGFloat(target.y))
            let color = RoadDecks.color(Int(target.level), ground: paint(0xffd84d))
            dot(ctx, point, target.allowed ? color : paint(0xde4946), c.zoom)
        }
        if let start = session.start {
            let line = session.preview?.line ?? []
            let colour = paint(session.preview?.allowed == false ? 0xde4946 : 0xffd84d)
            if let draft = session.preview, line.count >= 4 {
                if let corner = session.corner {
                    ctx.saveGState()
                    ctx.setLineDash(phase: 0, lengths: [4 / c.zoom, 4 / c.zoom])
                    ctx.setLineWidth(1.5 / c.zoom)
                    ctx.setStrokeColor(ink.withAlphaComponent(0.65).cgColor)
                    ctx.addLines(between: [start, corner, draft.fingerEnd])
                    ctx.strokePath()
                    ctx.restoreGState()
                    dot(ctx, corner, colour, c.zoom)
                }
                let width = CGFloat(session.road.width)
                for lane in draft.slips {
                    ghost(ctx, lane, width: width / CGFloat(session.road.forward), oneWay: true, colour: colour, zoom: c.zoom)
                }
                let from = draft.allowed ? Int(draft.fromLevel) : 0
                let to = draft.allowed ? Int(draft.toLevel) : 0
                let lines = draft.paths.isEmpty ? [line] : draft.paths
                for (i, points) in lines.enumerated() {
                    let reverse = draft.flipped || (session.paired && i >= lines.count / 2)
                    ghost(ctx, points, width: width, oneWay: session.road.backward == 0, colour: colour,
                          zoom: c.zoom, from: reverse ? to : from, to: reverse ? from : to)
                }
                RoadDecks.crossings(draft.marks, in: ctx, zoom: c.zoom)
                dot(ctx, draft.fingerEnd, RoadDecks.color(to, ground: colour), c.zoom)
            }
            dot(ctx, start, RoadDecks.color(Int(session.options.startLevel), ground: colour), c.zoom)
        }
    }

    private func ghost(_ ctx: CGContext, _ points: [Float], width: CGFloat, oneWay: Bool,
                       colour: UIColor, zoom: CGFloat, from: Int = 0, to: Int = 0) {
        let path = points.path(0, points.count / 2)
        RoadDecks.shadow(ctx, path: path, width: width, level: max(from, to))
        stroke(ctx, path, ink, width + 4)
        if from == to {
            stroke(ctx, path, RoadDecks.color(to, ground: colour), width)
        } else {
            RoadDecks.ramp(ctx, path: path, width: width, from: from, to: to, ground: colour)
        }
        if oneWay, let arrow = RoadArrow(points, offset: 0, count: points.count / 2) {
            direction(ctx, arrow, zoom: zoom)
        }
    }

    private func direction(_ ctx: CGContext, _ arrow: RoadArrow, zoom: CGFloat) {
        guard arrow.length * zoom > 24 else { return }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.translateBy(x: arrow.point.x, y: arrow.point.y)
        ctx.rotate(by: arrow.angle)
        ctx.scaleBy(x: 1 / zoom, y: 1 / zoom)
        for outline in [true, false] {
            ctx.setStrokeColor((outline ? UIColor.white : ink).cgColor)
            ctx.setLineWidth(outline ? 3.5 : 1.8)
            ctx.move(to: CGPoint(x: -5, y: 0))
            ctx.addLine(to: CGPoint(x: 5, y: 0))
            ctx.addLines(between: [CGPoint(x: 1, y: -3), CGPoint(x: 5, y: 0), CGPoint(x: 1, y: 3)])
            ctx.strokePath()
        }
    }

    // The front faces the road. Depth runs along the facing vector.
    // Draw the same roof and entrance for the preview and the finished lot.
    private func building(_ ctx: CGContext, _ plot: Plot, zoom: CGFloat, outline: UIColor? = nil) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.translateBy(x: CGFloat(plot.x), y: CGFloat(plot.y))
        // Catalogue art faces down, while a facing angle of zero points right.
        ctx.rotate(by: CGFloat(plot.facing) - .pi / 2)
        let w = CGFloat(plot.width)
        let h = CGFloat(plot.depth)
        let lot = CGRect(x: -w / 2, y: -h / 2, width: w, height: h)
        UIImage(named: "lot-\(plot.model)")?.draw(in: lot.insetBy(dx: -1, dy: -1))
        if let outline {
            ctx.setFillColor(outline.withAlphaComponent(0.22).cgColor)
            ctx.fill(lot)
            ctx.stroke(lot, width: 4 / zoom)
            ctx.setStrokeColor(outline.cgColor)
            ctx.stroke(lot, width: 2.5 / zoom)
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

    private func stroke(_ ctx: CGContext, _ path: CGPath, _ colour: UIColor, _ width: CGFloat) {
        guard path.boundingBox.intersects(ctx.boundingBoxOfClipPath.insetBy(dx: -width, dy: -width))
        else {
            return
        }
        ctx.setStrokeColor(colour.cgColor)
        ctx.setLineWidth(width)
        ctx.addPath(path)
        ctx.strokePath()
    }
}
