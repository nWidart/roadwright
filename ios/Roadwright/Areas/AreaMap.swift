import SwiftUI

struct AreaMap: UIViewRepresentable {
    let session: Session
    @ObservedObject var planner: AreaPlanner

    func makeUIView(context: Context) -> MapView {
        let map = MapView(session)
        map.planner = planner
        return map
    }

    func updateUIView(_ map: MapView, context: Context) { map.refresh() }
}

private func areaColor(_ id: Int) -> UIColor {
    let palette = [0x1555a4, 0x832782, 0x915000, 0x006248, 0xa33635]
    return paint(palette[(id - 1) % palette.count])
}

private extension Camera {
    func areaTransform(in bounds: CGRect) -> CGAffineTransform {
        CGAffineTransform(translationX: bounds.midX, y: bounds.midY)
            .scaledBy(x: zoom, y: zoom).translatedBy(x: -x, y: -y)
    }
}

func drawAreaPins(_ pins: [TownPin], in ctx: CGContext, bounds: CGRect, camera: Camera,
                  markets: [CGPoint] = []) {
    drawAreaPins(pins, in: ctx, bounds: bounds, ground: camera.areaTransform(in: bounds), markets: markets)
}

func drawAreaPins(_ pins: [TownPin], in ctx: CGContext, bounds: CGRect, ground: CGAffineTransform,
                  markets: [CGPoint] = []) {
    guard !pins.isEmpty || !markets.isEmpty else { return }
    let points = pins.map { CGPoint(x: $0.x, y: $0.y).applying(ground) }
    let shops = markets.map { $0.applying(ground) }.filter { bounds.contains($0) }
    var labels = AreaLabels(bounds: bounds, dots: points + shops)
    func dot(_ p: CGPoint, _ color: UIColor, outline: UIColor) {
        let frame = CGRect(x: p.x - 5, y: p.y - 5, width: 10, height: 10)
        ctx.setFillColor(color.cgColor)
        ctx.fillEllipse(in: frame)
        ctx.setStrokeColor(outline.cgColor)
        ctx.setLineWidth(2)
        ctx.strokeEllipse(in: frame)
    }
    for (pin, p) in zip(pins, points) where bounds.contains(p) {
        let color = areaColor(pin.id)
        dot(p, color, outline: .white)
        let text = pin.name as NSString
        let style = NSMutableParagraphStyle()
        style.lineBreakMode = .byTruncatingTail
        let attrs: [NSAttributedString.Key: Any] = [
            .font: UIFont.boldSystemFont(ofSize: 13), .foregroundColor: color, .paragraphStyle: style,
        ]
        let width = min(bounds.width - 8, 220, ceil(text.size(withAttributes: attrs).width) + 18)
        guard let frame = labels.place(at: p, width: width) else { continue }
        let tag = UIBezierPath(roundedRect: frame, cornerRadius: 7)
        paint(0xfffdf5).setFill()
        tag.fill()
        color.setStroke()
        tag.stroke()
        text.draw(in: frame.insetBy(dx: 8, dy: 5), withAttributes: attrs)
    }
    for shop in shops { dot(shop, paint(0xffd84d), outline: paint(0x2b3350)) }
}

private extension AreaBorder {
    func draw(_ ctx: CGContext, active: Bool, zoom: CGFloat) {
        let color = areaColor(pin.id)
        ctx.setFillColor(color.withAlphaComponent(active ? 0.26 : 0.12).cgColor)
        ctx.addPath(fill)
        ctx.fillPath()
        ctx.setStrokeColor(color.cgColor)
        ctx.setLineCap(.round)
        ctx.setLineWidth((active ? 3 : 1.5) / zoom)
        ctx.addPath(edge)
        ctx.strokePath()
    }
}

@MainActor
final class AreaPlanner: ObservableObject {
    @Published var camera: Camera?
    @Published var selected: Int?
    @Published var draft: AreaDraft?
    @Published private(set) var report: AreaReport
    private var borders: [AreaBorder] = []
    private var markets: [CGPoint] = []

    let controls: OrbitControls
    @Published var orbitEnabled: Bool

    // Only the two planner views share this centre. Never save it to the town.
    var orbitCamera: OrbitCamera {
        get {
            OrbitCamera(camera: camera ?? Camera(x: 0, y: 0, zoom: 1),
                        angle: controls.choice.angle, elevation: controls.choice.elevation)
        }
        set {
            controls.choice = OrbitChoice(enabled: true, angle: newValue.angle, elevation: newValue.elevation)
            camera = newValue.camera
        }
    }

    init(report: AreaReport, session: Session) {
        controls = OrbitControls(owner: session.cloud.user?.id)
        orbitEnabled = controls.choice.enabled && session.map?.snapshot.orbit != nil
        self.report = report
        refresh(report, select: nil)
    }

    // Paint without it. A new border takes the plan away.
    var ring: CGPoint? { draft == nil ? report.focus : nil }

    func showRing() {
        guard let ring else { return }
        // The scale of the web game. On a tilted map this is the middle too.
        camera = Camera(x: ring.x, y: ring.y, zoom: 1.25)
    }

    var marks: [MapMark] { ring.map { [MapMark(label: "Blue ring, for the plan of a second town", at: $0)] } ?? [] }

    var selection: MapArea? { report.areas.first { $0.id == selected } }

    func refresh(_ next: AreaReport, select id: Int?) {
        report = next
        borders = next.areas.map(AreaBorder.init)
        markets = next.plots.filter(\.open).map(\.pos)
        selected = next.areas.first { $0.id == id }?.id ?? next.areas.first?.id
        draft = nil
    }

    func fit(_ size: CGSize, map: MapPaths?, only id: Int? = nil) {
        var rect = CGRect.null
        for border in borders where id == nil || border.pin.id == id {
            rect = rect.union(border.fill.boundingBoxOfPath)
        }
        if id == nil {
            for road in map?.roads ?? [] { rect = rect.union(road.path.boundingBoxOfPath) }
            if let draft { rect = rect.union(AreaBorder(draft.area).fill.boundingBoxOfPath) }
        }
        if rect.isNull, let map { rect = map.openingFrame }
        if orbitEnabled, !rect.isNull {
            orbitCamera.fitAreas(rect, in: size)
            return
        }
        guard !rect.isNull else { camera = nil; return }
        let zoom = min(size.width / (rect.width + 140), size.height / (rect.height + 140))
        camera = Camera(x: rect.midX, y: rect.midY, zoom: min(2, max(0.03, zoom)))
    }

    func draw(in ctx: CGContext, bounds: CGRect, camera c: Camera) {
        draw(in: ctx, bounds: bounds, ground: c.areaTransform(in: bounds), zoom: c.zoom)
    }

    func draw(in ctx: CGContext, bounds: CGRect, camera: OrbitCamera) {
        let center = CGPoint(x: bounds.midX, y: bounds.midY)
        draw(in: ctx, bounds: bounds, ground: OrbitHighway.ground(camera: camera, center: center),
             zoom: camera.camera.zoom)
    }

    private func draw(in ctx: CGContext, bounds: CGRect, ground: CGAffineTransform, zoom: CGFloat) {
        ctx.saveGState()
        ctx.concatenate(ground)
        var pins: [TownPin] = []
        for border in borders where border.pin.id != draft?.area.id {
            let active = draft == nil && border.pin.id == selected
            border.draw(ctx, active: active, zoom: zoom)
            if active { pins.insert(border.pin, at: 0) } else { pins.append(border.pin) }
        }
        if let draft {
            AreaBorder(draft.area).draw(ctx, active: true, zoom: zoom)
            if let p = draft.cursor, draft.brush != .box {
                let r = CGFloat(draft.brush.rawValue)
                ctx.setStrokeColor((draft.mode == .erase ? UIColor.systemRed : .white).cgColor)
                ctx.setLineWidth(2 / zoom)
                ctx.strokeEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2))
            }
        }
        ctx.restoreGState()
        drawAreaPins(pins, in: ctx, bounds: bounds, ground: ground, markets: markets)
        if let ring {
            let at = ring.applying(ground)
            let circle = CGRect(x: at.x - 11, y: at.y - 11, width: 22, height: 22)
            for (color, width) in [(UIColor.white, 6.0), (paint(0x1555a4), 3.0)] {
                ctx.setStrokeColor(color.cgColor)
                ctx.setLineWidth(width)
                ctx.strokeEllipse(in: circle)
            }
        }
    }
}
