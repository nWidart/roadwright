import UIKit

extension RoadGrid {
    func draw(in ctx: CGContext, block: Int, zoom: CGFloat, colour: UIColor, pin: (CGPoint) -> Void) {
        let stops = guide(block: block)
        guard let first = stops.first, let last = stops.last else { return }
        if stops.count > 1 {
            let path = CGMutablePath()
            path.move(to: first)
            path.addLine(to: last)
            let angle = atan2(last.y - first.y, last.x - first.x)
            let dx = sin(angle) * 12 / zoom, dy = cos(angle) * 12 / zoom
            for point in stops {
                path.move(to: CGPoint(x: point.x - dx, y: point.y + dy))
                path.addLine(to: CGPoint(x: point.x + dx, y: point.y - dy))
            }
            for outline in [true, false] {
                ctx.setStrokeColor((outline ? paint(0x2b3350) : colour).cgColor)
                ctx.setLineWidth((outline ? 5 : 2.5) / zoom)
                ctx.addPath(path)
                ctx.strokePath()
            }
            pin(last)
        }
        pin(first)
    }
}

extension TrafficBrush {
    func draw(in ctx: CGContext, zoom: CGFloat) {
        guard !path.isEmpty else { return }
        let tint = paint(0xde4946)
        let tip = path.point(path.count - 2)
        let area = CGRect(origin: tip, size: .zero).insetBy(dx: -18, dy: -18)
        if path.count == 2 {
            ctx.setFillColor(tint.withAlphaComponent(0.18).cgColor)
            ctx.fillEllipse(in: area)
        } else {
            ctx.setStrokeColor(tint.withAlphaComponent(0.18).cgColor)
            ctx.setLineWidth(36)
            ctx.addPath(path.path(0, path.count / 2))
            ctx.strokePath()
        }
        ctx.setLineWidth(1.5 / zoom)
        ctx.setStrokeColor(tint.cgColor)
        ctx.strokeEllipse(in: area)
        let radius = max(3, 5 / zoom)
        for i in stride(from: 0, to: vehicles.count, by: 2) {
            let ring = CGRect(origin: vehicles.point(i), size: .zero).insetBy(dx: -radius, dy: -radius)
            ctx.setStrokeColor(UIColor.white.cgColor)
            ctx.setLineWidth(4 / zoom)
            ctx.strokeEllipse(in: ring)
            ctx.setStrokeColor(tint.cgColor)
            ctx.setLineWidth(2 / zoom)
            ctx.strokeEllipse(in: ring)
        }
    }
}

enum BusLaneMark {
    static let blue = paint(0x2353a0)

    static func sign(in ctx: CGContext) {
        ctx.setFillColor(blue.cgColor)
        ctx.setStrokeColor(UIColor.white.cgColor)
        ctx.setLineWidth(0.16)
        ctx.addEllipse(in: CGRect(x: -1, y: -1, width: 2, height: 2))
        ctx.drawPath(using: .fillStroke)
        ctx.setFillColor(UIColor.white.cgColor)
        ctx.fill(CGRect(x: -0.5, y: -0.61, width: 1, height: 1.08))
        for x in [-0.4, 0.21] {
            ctx.fill(CGRect(x: x, y: 0.45, width: 0.19, height: 0.18))
        }
        ctx.setFillColor(blue.cgColor)
        ctx.fill(CGRect(x: -0.37, y: -0.45, width: 0.74, height: 0.45))
    }
}

extension RoadPin {
    func highlightKerb(in ctx: CGContext, zoom: CGFloat) {
        guard outward.count == 2 else { return }
        let edge = CGPoint(x: CGFloat(x), y: CGFloat(y))
        let tip = CGPoint(x: edge.x + CGFloat(outward[0]) * 19 / zoom,
                          y: edge.y + CGFloat(outward[1]) * 19 / zoom)
        ctx.saveGState()
        defer { ctx.restoreGState() }
        for outline in [true, false] {
            ctx.setStrokeColor(paint(outline ? 0x2b3350 : 0xffd84d).cgColor)
            ctx.setLineWidth((outline ? 6 : 3) / zoom)
            ctx.addLines(between: [edge, tip])
            ctx.strokePath()
        }
        MapHighlight.ring(ctx, at: tip, radius: 5, color: .systemYellow, zoom: zoom)
    }
}

extension RoadPlan {
    func drawBuildingEffects(in ctx: CGContext, zoom: CGFloat) {
        for i in stride(from: 0, to: buildings.count, by: 6) {
            let width = CGFloat(buildings[i + 3]), depth = CGFloat(buildings[i + 4])
            let box = CGRect(x: -depth / 2, y: -width / 2, width: depth, height: width)
            let colour = paint(buildings[i + 5] == 0 ? 0x44dbad : buildings[i + 5] == 1 ? 0xde4946 : 0xaa77ee)
            ctx.saveGState()
            ctx.translateBy(x: CGFloat(buildings[i]), y: CGFloat(buildings[i + 1]))
            ctx.rotate(by: CGFloat(buildings[i + 2]))
            ctx.setFillColor(colour.withAlphaComponent(0.55).cgColor)
            ctx.fill(box)
            ctx.setStrokeColor(colour.cgColor)
            ctx.stroke(box, width: 2 / zoom)
            ctx.restoreGState()
        }
    }
}
