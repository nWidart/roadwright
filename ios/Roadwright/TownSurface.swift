import SwiftUI

struct TownSurface: UIViewRepresentable {
    @ObservedObject var session: Session

    func makeUIView(context: Context) -> MapView { MapView(session) }
    func updateUIView(_ view: MapView, context: Context) { view.setNeedsDisplay() }
}

private func paint(_ rgb: Int) -> UIColor {
    UIColor(
        red: CGFloat(rgb >> 16) / 255, green: CGFloat(rgb >> 8 & 255) / 255,
        blue: CGFloat(rgb & 255) / 255, alpha: 1)
}

private let ink = paint(0x2b3350)
private let water = paint(0x74c7ec)

final class MapView: UIView {
    private let session: Session
    private var finger: CGPoint?
    private var fingers = Set<UITouch>()
    private var stroke: Stroke?
    private var hold: Task<Void, Never>?
    private var viewCamera: Camera {
        if let c = session.camera, abs(c.x) < 1e6, abs(c.y) < 1e6 {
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
    }

    required init?(coder: NSCoder) { nil }

    private var midpoint: CGPoint { CGPoint(x: bounds.midX, y: bounds.midY) }

    private func endStroke(cancelled: Bool = true) {
        hold?.cancel()
        finger = nil
        if cancelled && stroke != nil { session.cancelTouch() }
        stroke = nil
        setNeedsDisplay()
    }

    // Once a second finger lands, neither finger can lay road until
    // both have lifted. This also covers a pinch with very little motion.
    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        fingers.formUnion(touches)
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
        let previous = first.previousLocation(in: self)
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
        session.camera = c
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        fingers.subtract(touches)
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
        ctx.saveGState()
        drawMap(ctx, paths: paths, camera: c, center: midpoint)
        ctx.restoreGState()
        if let finger, session.drawing {
            var insets = window?.safeAreaInsets ?? safeAreaInsets
            insets.bottom += 110 // Leave room for the tool bar and placement feedback.
            let lens = Magnifier(finger: finger, bounds: bounds.inset(by: insets))
            let anchor = c.world(finger, center: midpoint)
            ctx.saveGState()
            ctx.addEllipse(in: lens.frame)
            ctx.clip()
            ctx.setFillColor(backgroundColor!.cgColor)
            ctx.fill(lens.frame)
            drawMap(
                ctx, paths: paths, camera: Camera(x: anchor.x, y: anchor.y, zoom: c.zoom * 1.8),
                center: lens.center)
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

    private func drawMap(_ ctx: CGContext, paths: MapPaths, camera c: Camera, center: CGPoint) {
        let map = paths.snapshot
        ctx.translateBy(x: center.x, y: center.y)
        ctx.scaleBy(x: c.zoom, y: c.zoom)
        ctx.translateBy(x: -c.x, y: -c.y)
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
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
        for outline in [true, false] {
            for (speed, width, path) in paths.roads {
                let colour = speed >= 12 ? paint(0xffe9a8) : paint(0xfbf7ec)
                stroke(ctx, path, outline ? ink : colour, width + (outline ? 3 : 0))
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
        let vehicles = session.status?.positions ?? []
        for i in stride(from: 0, to: vehicles.count, by: 5) {
            let p = vehicles.point(i)
            ctx.saveGState()
            ctx.translateBy(x: p.x, y: p.y)
            ctx.rotate(by: CGFloat(vehicles[i + 2]))
            let body = CGRect(x: -5, y: -1.5, width: 5, height: 3)
            ctx.setFillColor(paint(vehicles[i + 4] == 3 ? 0xffd84d : 0xf2695c).cgColor)
            ctx.fill(body)
            ctx.setStrokeColor(ink.cgColor)
            ctx.stroke(body, width: 0.9)
            ctx.restoreGState()
        }
        guard session.drawing else { return }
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
        if let target = session.target {
            let point = CGPoint(x: CGFloat(target.x), y: CGFloat(target.y))
            dot(ctx, point, paint(target.allowed ? 0xffd84d : 0xde4946), c.zoom)
        }
        if let start = session.start {
            let line = session.preview?.line ?? []
            let colour = paint(session.preview?.allowed == false ? 0xde4946 : 0xffd84d)
            var ends = [start]
            if line.count >= 4 {
                if let corner = session.corner {
                    ctx.saveGState()
                    ctx.setLineDash(phase: 0, lengths: [4 / c.zoom, 4 / c.zoom])
                    ctx.setLineWidth(1.5 / c.zoom)
                    ctx.setStrokeColor(ink.withAlphaComponent(0.65).cgColor)
                    ctx.addLines(between: [start, corner, line.point(line.count - 2)])
                    ctx.strokePath()
                    ctx.restoreGState()
                    dot(ctx, corner, colour, c.zoom)
                }
                let path = line.path(0, line.count / 2)
                stroke(ctx, path, ink, 11)
                stroke(ctx, path, colour, 7)
                ends = [line.point(0), line.point(line.count - 2)]
            }
            for p in ends { dot(ctx, p, colour, c.zoom) }
        }
    }

    // The front faces the road. Depth runs along the facing vector.
    // Draw the same roof and entrance for the preview and the finished lot.
    private func building(_ ctx: CGContext, _ plot: Plot, zoom: CGFloat, outline: UIColor? = nil) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.translateBy(x: CGFloat(plot.x), y: CGFloat(plot.y))
        ctx.rotate(by: CGFloat(plot.facing))
        let w = CGFloat(plot.depth)
        let h = CGFloat(plot.width)
        let lot = CGRect(x: -w / 2, y: -h / 2, width: w, height: h)
        ctx.setFillColor(paint(0xd3ecaa).cgColor)
        ctx.fill(lot)
        let roof = lot.insetBy(dx: w * 0.15, dy: h * 0.12)
        ctx.setFillColor(ink.withAlphaComponent(0.3).cgColor)
        ctx.fill(roof.offsetBy(dx: 2, dy: 3))
        ctx.setFillColor(paint(0xfbf7ec).cgColor)
        ctx.fill(CGRect(x: roof.maxX, y: -1.5, width: w * 0.15 + 3, height: 3))
        let kind = session.choices[Int(plot.model)].kind
        let color = [0xf2695c, 0x3f8fe8, 0x817bd5, 0xf6c12c][Int(kind)]
        ctx.setFillColor(paint(color).cgColor)
        ctx.fill(roof)
        ctx.setStrokeColor(ink.cgColor)
        ctx.stroke(roof, width: 1.5)
        ctx.setFillColor(UIColor.white.withAlphaComponent(0.28).cgColor)
        ctx.fill(CGRect(x: roof.minX, y: roof.minY, width: roof.width / 2, height: roof.height))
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
