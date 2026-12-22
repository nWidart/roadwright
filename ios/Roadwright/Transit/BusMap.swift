import SwiftUI

let busColours = [0x006e67, 0x255cc4, 0xb64a0c, 0x7741b5, 0xb9275b, 0x39732e, 0x454398, 0x895237]
let busNames = ["Teal", "Blue", "Orange", "Violet", "Rose", "Green", "Indigo", "Brown"]

func busColour(_ i: Int) -> Color { Color(paint(busColours[i])) }

extension BusLine {
    var color: UIColor { paint(busColours[tint]) }
}

extension Transit {
    private var selected: UInt32? { draft?.id ?? focus }
    private var route: [CGPoint] { draft?.stops ?? selected.flatMap { line($0)?.stops } ?? [] }
    private var accent: UIColor {
        draft.map { paint(busColours[$0.colour]) } ?? selected.flatMap { line($0)?.color } ?? paint(busColours[0])
    }

    // The way of each line and the reach of a draft. They lie under the
    // vehicles, so the buses still show.
    func drawRoutes(in ctx: CGContext, zoom: CGFloat,
                    project: (CGPoint, Double) -> CGPoint = { point, _ in point },
                    ground: CGAffineTransform = .identity) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)

        func trace(_ legs: [[BusPoint]], color: UIColor, width: CGFloat) {
            ctx.setStrokeColor(color.cgColor)
            ctx.setLineWidth(width / zoom)
            for leg in legs where !leg.isEmpty {
                ctx.addLines(between: leg.map { project($0.point, $0.level) })
                ctx.strokePath()
            }
        }

        for line in lines where line.id != selected && !alone {
            let opacity = selected == nil && !line.paused ? 0.8 : 0.28
            trace(paths[line.id] ?? [], color: line.color.withAlphaComponent(opacity), width: 3)
        }
        if let selected {
            let legs = draft == nil ? paths[selected] ?? [] : plan?.paths ?? []
            trace(legs, color: .white, width: 6)
            trace(legs, color: accent, width: 4)
        }
        if draft != nil {
            ctx.concatenate(ground)
            for p in route {
                circle(ctx, p, plan?.reach ?? 100, accent.withAlphaComponent(0.08),
                       accent.withAlphaComponent(0.45), 1 / zoom)
            }
        }
    }

    private func circle(_ ctx: CGContext, _ p: CGPoint, _ radius: CGFloat, _ fill: UIColor, _ edge: UIColor, _ width: CGFloat) {
        ctx.setFillColor(fill.cgColor)
        ctx.setStrokeColor(edge.cgColor)
        ctx.setLineWidth(width)
        ctx.addEllipse(in: CGRect(around: p, radius))
        ctx.drawPath(using: .fillStroke)
    }

    // The stops and the numbers of the selected line. Over the vehicles and
    // the signs, so that the numbers can be read.
    func drawStops(in ctx: CGContext, zoom: CGFloat, project: (CGPoint) -> CGPoint = { $0 }) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        let route = route
        for stop in visibleStops where !route.contains(stop.pos) {
            circle(ctx, project(stop.pos), 6 / zoom, .white, paint(0x2b3350), 2.5 / zoom)
        }
        for (index, stop) in route.enumerated() {
            let point = project(stop)
            circle(ctx, point, 11 / zoom, accent, .white, 2 / zoom)
            ctx.saveGState()
            ctx.translateBy(x: point.x, y: point.y)
            ctx.scaleBy(x: 1 / zoom, y: 1 / zoom)
            let label = "\(index + 1)" as NSString
            let style: [NSAttributedString.Key: Any] = [
                .font: UIFont.boldSystemFont(ofSize: 12), .foregroundColor: UIColor.white,
            ]
            let size = label.size(withAttributes: style)
            label.draw(at: CGPoint(x: -size.width / 2, y: -size.height / 2), withAttributes: style)
            ctx.restoreGState()
        }
    }
}
