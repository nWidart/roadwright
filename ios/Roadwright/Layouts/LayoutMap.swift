import UIKit

enum LayoutMap {
    static func draw(_ draft: LayoutPreview, in ctx: CGContext, zoom: CGFloat,
                     arrow: @escaping (RoadArrow) -> Void) {
        let color = draft.allowed ? paint(0x44dbad) : paint(0xf24b44)
        if let ring = draft.ring {
            let r = CGFloat(ring.radius)
            let circle = CGRect(x: CGFloat(ring.x) - r, y: CGFloat(ring.y) - r,
                                width: 2 * r, height: 2 * r)
            let width = max(2 / zoom, CGFloat(ring.width))
            ctx.setStrokeColor(paint(0x2b3350).cgColor)
            ctx.setLineWidth(width + 2.5 / zoom)
            ctx.strokeEllipse(in: circle)
            ctx.setStrokeColor(color.cgColor)
            ctx.setLineWidth(width)
            ctx.strokeEllipse(in: circle)
            ctx.setLineWidth(2 / zoom)
            ctx.setStrokeColor(paint(0x2b3350).cgColor)
            ctx.setFillColor(paint(draft.allowed ? 0xffd84d : 0xffffff).cgColor)
            for i in stride(from: 0, to: ring.meets.count, by: 2) {
                let p = ring.meets.point(i)
                ctx.addEllipse(in: CGRect(origin: p, size: .zero).insetBy(dx: -5 / zoom, dy: -5 / zoom))
                ctx.drawPath(using: .fillStroke)
            }
        } else {
            ramps(draft.roads, in: ctx, zoom: zoom, color: color, arrow: arrow)
        }
    }

    // Draw the upper deck last, including its outline. Use the same
    // geometry for the catalogue and the full-size placement preview.
    static func ramps(_ roads: [LayoutRoad], in ctx: CGContext, zoom: CGFloat,
                      color: UIColor? = nil, arrow: ((RoadArrow) -> Void)? = nil) {
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        for raised in [false, true] {
            let layer = roads.filter { $0.raised == raised }
            let surface = color ?? paint(raised ? 0x85d7ff : 0xffe9a8)
            for outline in [true, false] {
                ctx.setStrokeColor((outline ? paint(0x2b3350) : surface).cgColor)
                for road in layer {
                    let width = max(CGFloat(road.width), 1.6 / zoom)
                    ctx.setLineWidth(width + (outline ? 2 / zoom : 0))
                    ctx.addPath(road.points.path(0, road.points.count / 2))
                    ctx.strokePath()
                }
            }
            if let arrow {
                for road in layer where road.oneWay {
                    if let mark = RoadArrow(road.points, offset: 0, count: road.points.count / 2) {
                        arrow(mark)
                    }
                }
            }
        }
    }
}
