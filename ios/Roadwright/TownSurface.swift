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

final class MapView: UIView, UIGestureRecognizerDelegate {
    private let session: Session
    private var finger: CGPoint?
    private var dragStart: CGPoint?
    private var navigating = false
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
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(zoom))
        pinch.delegate = self
        addGestureRecognizer(pinch)
        let pan = UIPanGestureRecognizer(target: self, action: #selector(drag))
        pan.delegate = self
        addGestureRecognizer(pan)
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tap)))
    }

    required init?(coder: NSCoder) { nil }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool {
        other is UIPanGestureRecognizer
    }

    // UIKit waits for motion before a pan begins. Keep the actual first
    // touch so even a fast swipe starts on the road under the finger.
    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        if let pan = gestureRecognizer as? UIPanGestureRecognizer, pan.numberOfTouches == 0 {
            dragStart = touch.location(in: self)
        }
        return !session.loading
    }

    private var midpoint: CGPoint { CGPoint(x: bounds.midX, y: bounds.midY) }

    private func place(_ point: CGPoint) {
        session.point(
            viewCamera.world(point, center: midpoint), reach: Float(min(36, max(3, 16 / viewCamera.zoom))))
    }

    @objc private func tap(_ gesture: UITapGestureRecognizer) {
        guard session.drawing else { return }
        let point = gesture.location(in: self)
        if session.aiming {
            let at = viewCamera.world(point, center: midpoint)
            session.camera = Camera(x: at.x, y: at.y, zoom: viewCamera.zoom)
        } else {
            place(point)
        }
    }

    @objc private func zoom(_ gesture: UIPinchGestureRecognizer) {
        let location = gesture.location(in: self)
        session.camera = viewCamera.zoomed(by: gesture.scale, at: location, center: midpoint)
        gesture.scale = 1
        if gesture.state == .ended && !session.drawing { session.save() }
    }

    @objc private func drag(_ gesture: UIPanGestureRecognizer) {
        let point = gesture.location(in: self)
        let delta = gesture.translation(in: self)
        gesture.setTranslation(.zero, in: self)
        if gesture.state == .began {
            navigating = !session.drawing || session.aiming
        }
        if gesture.numberOfTouches > 1 { navigating = true }
        finger = !navigating && gesture.state == .changed ? point : nil
        setNeedsDisplay()
        if navigating {
            var c = viewCamera
            c.x -= delta.x / c.zoom
            c.y -= delta.y / c.zoom
            session.camera = c
            if gesture.state == .ended && !session.drawing { session.save() }
        } else if gesture.state == .changed || gesture.state == .ended {
            if session.start == nil, let dragStart { place(dragStart) }
            place(point)
        }
    }

    override func draw(_ rect: CGRect) {
        guard let paths = session.map, let ctx = UIGraphicsGetCurrentContext() else { return }
        let c = viewCamera
        ctx.saveGState()
        drawMap(ctx, paths: paths, camera: c, center: midpoint)
        ctx.restoreGState()
        if let finger, session.drawing && !session.aiming {
            let lens = Magnifier(finger: finger, bounds: bounds)
            let anchor = c.world(finger, center: midpoint)
            ctx.saveGState()
            ctx.addEllipse(in: lens.frame)
            ctx.clip()
            ctx.setFillColor(backgroundColor!.cgColor)
            ctx.fill(lens.frame)
            drawMap(
                ctx, paths: paths, camera: Camera(x: anchor.x, y: anchor.y, zoom: c.zoom * 2),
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
        for (kind, width, path) in paths.terrain {
            if kind == 2 {
                stroke(ctx, path, paint(0xf3e3a6), width + 10)
                stroke(ctx, path, paint(0x3f93c4), width + 2)
                stroke(ctx, path, water, width)
            } else {
                ctx.setFillColor((kind == 1 ? paint(0xa3a8bc) : kind == 3 ? paint(0x73c44b) : water).cgColor)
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
            let model = Int(buildings[i + 3])
            let w = CGFloat(buildings[i + 4])
            let h = CGFloat(buildings[i + 5])
            ctx.saveGState()
            ctx.translateBy(x: p.x, y: p.y)
            ctx.rotate(by: CGFloat(buildings[i + 2]))
            let lot = CGRect(x: -w / 2, y: -h / 2, width: w, height: h)
            ctx.setFillColor(paint(0xd3ecaa).cgColor)
            ctx.fill(lot)
            let roof = lot.insetBy(dx: w * 0.15, dy: h * 0.12)
            ctx.setFillColor(ink.withAlphaComponent(0.3).cgColor)
            ctx.fill(roof.offsetBy(dx: 2, dy: 3))
            ctx.setFillColor(paint(model < 3 ? 0xf2695c : model < 9 ? 0x3f8fe8 : 0xf6c12c).cgColor)
            ctx.fill(roof)
            ctx.setStrokeColor(ink.cgColor)
            ctx.stroke(roof, width: 1.5)
            ctx.setFillColor(UIColor.white.withAlphaComponent(0.28).cgColor)
            ctx.fill(CGRect(x: roof.minX, y: roof.minY, width: roof.width / 2, height: roof.height))
            ctx.restoreGState()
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
        if session.drawing && session.aiming {
            let r = 17 / c.zoom
            let ring = CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r)
            ctx.setLineWidth(4 / c.zoom)
            ctx.setStrokeColor(UIColor.white.cgColor)
            ctx.strokeEllipse(in: ring)
            ctx.setLineWidth(2 / c.zoom)
            ctx.setStrokeColor(ink.cgColor)
            ctx.strokeEllipse(in: ring)
            if let target = session.target {
                let x = CGFloat(target.x)
                let y = CGFloat(target.y)
                let radius = 6 / c.zoom
                ctx.setFillColor(paint(target.allowed ? 0xffd84d : 0xde4946).cgColor)
                let dot = CGRect(x: x - radius, y: y - radius, width: 2 * radius, height: 2 * radius)
                ctx.fillEllipse(in: dot)
                ctx.strokeEllipse(in: dot)
            }
        }
        if let start = session.start {
            let line = session.preview?.line ?? []
            let colour = paint(session.preview?.allowed == false ? 0xde4946 : 0xffd84d)
            var ends = [start]
            if line.count >= 4 {
                let path = line.path(0, line.count / 2)
                stroke(ctx, path, ink, 11)
                stroke(ctx, path, colour, 7)
                ends = [line.point(0), line.point(line.count - 2)]
            }
            for p in ends {
                let r = 9 / c.zoom
                let dot = CGRect(x: p.x - r, y: p.y - r, width: 2 * r, height: 2 * r)
                ctx.setFillColor(colour.cgColor)
                ctx.fillEllipse(in: dot)
                ctx.setStrokeColor(ink.cgColor)
                ctx.setLineWidth(2 / c.zoom)
                ctx.strokeEllipse(in: dot)
            }
        }
    }

    private func stroke(_ ctx: CGContext, _ path: CGPath, _ colour: UIColor, _ width: CGFloat) {
        guard path.boundingBox.intersects(ctx.boundingBoxOfClipPath.insetBy(dx: -width, dy: -width)) else {
            return
        }
        ctx.setStrokeColor(colour.cgColor)
        ctx.setLineWidth(width)
        ctx.addPath(path)
        ctx.strokePath()
    }
}
