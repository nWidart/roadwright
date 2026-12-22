import UIKit

// The marks that the tools and labels lay over the map. FlatPainter paints
// the map itself.
struct MapArtwork {
    // The ground of the 3D view.
    static let grass = paint(0xa8d672)
    private let ink = paint(0x2b3350)

    func direction(_ ctx: CGContext, _ arrow: RoadArrow, zoom: CGFloat) {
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

    // The same paint for the preview and the finished lot.
    func building(_ ctx: CGContext, _ plot: Plot, zoom: CGFloat, outline: UIColor? = nil) {
        FlatPainter(ctx, zoom: zoom, scale: abs(ctx.ctm.a)).paint(FlatScene.Lot(plot, art: .shared))
        guard let outline else { return }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.translateBy(x: CGFloat(plot.x), y: CGFloat(plot.y))
        ctx.rotate(by: CGFloat(plot.facing) - .pi / 2)
        let w = CGFloat(plot.width), h = CGFloat(plot.depth)
        let lot = CGRect(x: -w / 2, y: -h / 2, width: w, height: h)
        ctx.setFillColor(outline.withAlphaComponent(0.22).cgColor)
        ctx.fill(lot)
        ctx.stroke(lot, width: 4 / zoom)
        ctx.setStrokeColor(outline.cgColor)
        ctx.stroke(lot, width: 2.5 / zoom)
    }

    func stroke(_ ctx: CGContext, _ path: CGPath, _ colour: UIColor, _ width: CGFloat) {
        ctx.setStrokeColor(colour.cgColor)
        ctx.setLineWidth(width)
        ctx.addPath(path)
        ctx.strokePath()
    }
}

extension MapArtwork {
    // These lines stay the same size at every zoom.
    func landBoundary(_ ctx: CGContext, paths: MapPaths, zoom: CGFloat) {
        guard !paths.boundary.isEmpty else { return }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        let edge = CGMutablePath()
        for (a, b) in paths.boundary {
            edge.move(to: a)
            edge.addLine(to: b)
        }
        stroke(ctx, edge, ink.withAlphaComponent(0.6), 3 / zoom)
        ctx.setLineDash(phase: 0, lengths: [6 / zoom, 6 / zoom])
        stroke(ctx, edge, paint(0xfff8dc), 1.5 / zoom)
    }

    func roadTargets(_ ctx: CGContext, paths: MapPaths, mode: RoadMode, zoom: CGFloat) {
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -10 / zoom, dy: -10 / zoom)
        for arrow in paths.directions where visible.contains(arrow.point) {
            direction(ctx, arrow, zoom: zoom)
        }
        if mode == .draw || mode == .reshape {
            for end in paths.ends where visible.contains(end.point) {
                let color = RoadDecks.color(Int(end.level), ground: paint(0xffd84d))
                MapHighlight.ring(ctx, at: end.point, radius: 6, color: color, zoom: zoom)
            }
        } else if mode.widening || mode == .removeLane || mode == .paint {
            ctx.saveGState()
            defer { ctx.restoreGState() }
            ctx.setLineDash(phase: 0, lengths: [4 / zoom, 5 / zoom])
            for road in paths.roads where road.bounds.intersects(visible) && road.width * zoom >= 7 {
                let edges = road.path.copy(strokingWithWidth: road.width, lineCap: .butt, lineJoin: .round, miterLimit: 1)
                stroke(ctx, edges, paint(0xffd84d), 1.5 / zoom)
            }
        }
    }
}

enum MapHighlight {
    static func ring(_ ctx: CGContext, at point: CGPoint, radius: CGFloat, color: UIColor, zoom: CGFloat) {
        let r = radius / zoom
        let ring = CGRect(origin: point, size: .zero).insetBy(dx: -r, dy: -r)
        ctx.setStrokeColor(paint(0x2b3350).cgColor)
        ctx.setLineWidth(5 / zoom)
        ctx.strokeEllipse(in: ring)
        ctx.setStrokeColor(color.cgColor)
        ctx.setLineWidth(2.5 / zoom)
        ctx.strokeEllipse(in: ring)
    }
}
