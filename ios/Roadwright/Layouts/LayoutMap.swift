import SwiftUI
import UIKit

enum LayoutMap {
    static func draw(_ draft: LayoutPreview, in ctx: CGContext, zoom: CGFloat,
                     arrow: @escaping (RoadArrow) -> Void) {
        // The map has drawn the finished look already. Only show where it fails.
        if draft.finished != nil {
            conflicts(draft.conflicts, in: ctx, zoom: zoom, radius: 7, cross: true)
            return
        }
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
        } else {
            ramps(draft.roads, in: ctx, zoom: zoom,
                  color: draft.conflicts.isEmpty ? color : paint(0x9fc8df),
                  conflicts: draft.conflicts, arrow: arrow)
            for lane in draft.lanes {
                for outline in [true, false] {
                    ctx.setStrokeColor(paint(outline ? 0x2b3350 : 0xffd84d).cgColor)
                    ctx.setLineWidth(max(2, 2 / zoom) + (outline ? 1.5 / zoom : 0))
                    ctx.addPath(lane.path(0, lane.count / 2))
                    ctx.strokePath()
                }
                if let mark = RoadArrow(lane, offset: 0, count: lane.count / 2) { arrow(mark) }
            }
        }
        let meets = draft.ring?.meets ?? draft.meets
        if !meets.isEmpty {
            ctx.setLineWidth(2 / zoom)
            ctx.setStrokeColor(paint(0x2b3350).cgColor)
            ctx.setFillColor(paint(draft.allowed ? 0xffd84d : 0xffffff).cgColor)
            for i in stride(from: 0, to: meets.count, by: 2) {
                let p = meets.point(i)
                ctx.addEllipse(in: CGRect(origin: p, size: .zero).insetBy(dx: -5 / zoom, dy: -5 / zoom))
                ctx.drawPath(using: .fillStroke)
            }
        }
    }

    // Draw the upper deck last, including its outline. Use the same
    // geometry for the catalogue and the full-size placement preview.
    static func ramps(_ roads: [LayoutRoad], in ctx: CGContext, zoom: CGFloat,
                      color: UIColor? = nil, conflicts: [Float] = [], arrow: ((RoadArrow) -> Void)? = nil) {
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        let blocked = Set(stride(from: 2, to: conflicts.count, by: 3).map { Int(conflicts[$0]) })
        for raised in [false, true] {
            let layer = roads.enumerated().filter { $0.element.raised == raised }
            let surface = color ?? paint(raised ? 0x85d7ff : 0xffe9a8)
            for outline in [true, false] {
                for (index, road) in layer {
                    let fill = blocked.contains(index) ? paint(0xf24b44) : surface
                    ctx.setStrokeColor((outline ? paint(0x2b3350) : fill).cgColor)
                    let width = max(CGFloat(road.width), 1.6 / zoom)
                    ctx.setLineWidth(width + (outline ? 2 / zoom : 0))
                    ctx.addPath(road.points.path(0, road.points.count / 2))
                    ctx.strokePath()
                }
            }
            if let arrow {
                for (_, road) in layer where road.oneWay {
                    if let mark = RoadArrow(road.points, offset: 0, count: road.points.count / 2) {
                        arrow(mark)
                    }
                }
            }
        }
        Self.conflicts(conflicts, in: ctx, zoom: zoom, radius: arrow == nil ? 3 : 7, cross: arrow != nil)
    }

    private static func conflicts(_ conflicts: [Float], in ctx: CGContext, zoom: CGFloat, radius: CGFloat, cross: Bool) {
        for i in stride(from: 0, to: conflicts.count, by: 3) {
            let p = conflicts.point(i)
            let radius = radius / zoom
            ctx.setFillColor(paint(0xf24b44).cgColor)
            ctx.setStrokeColor(paint(0x2b3350).cgColor)
            ctx.setLineWidth(1.5 / zoom)
            ctx.addEllipse(in: CGRect(origin: p, size: .zero).insetBy(dx: -radius, dy: -radius))
            ctx.drawPath(using: .fillStroke)
            if cross {
                let r = 3 / zoom
                ctx.setStrokeColor(UIColor.white.cgColor)
                ctx.setLineWidth(2 / zoom)
                for dy in [-r, r] {
                    ctx.move(to: CGPoint(x: p.x - r, y: p.y - dy))
                    ctx.addLine(to: CGPoint(x: p.x + r, y: p.y + dy))
                }
                ctx.strokePath()
            }
        }
    }
}

struct InterchangeOverview: View {
    let draft: LayoutPreview

    var body: some View {
        Canvas { context, size in
            var bounds = CGRect.null
            for road in draft.roads {
                bounds = bounds.union(road.points.path(0, road.points.count / 2).boundingBoxOfPath)
            }
            guard !bounds.isEmpty else { return }
            let zoom = (min(size.width, size.height) - 10) / max(bounds.width, bounds.height)
            context.translateBy(x: size.width / 2, y: size.height / 2)
            context.scaleBy(x: zoom, y: zoom)
            context.translateBy(x: -bounds.midX, y: -bounds.midY)
            context.withCGContext { ctx in
                LayoutMap.ramps(draft.roads, in: ctx, zoom: zoom, color: paint(0x9fc8df),
                                conflicts: draft.conflicts)
            }
        }
        .frame(width: 56, height: 56)
        .accessibilityHidden(true)
    }
}
