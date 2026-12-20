import UIKit

// Only draw the immutable snapshot here. The same painter runs on the
// map view, in the lens, and off the main thread for the overview.
struct MapArtwork {
    static let markingZoom: CGFloat = 0.65
    static let grass = paint(0xa8d672)
    private let ink = paint(0x2b3350)
    private let water = paint(0x74c7ec)

    func draw(in ctx: CGContext, paths: MapPaths, zoom: CGFloat) {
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
            guard path.boundingBox.intersects(visible.insetBy(dx: -width, dy: -width)) else { continue }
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
            let region = CGMutablePath()
            region.addRect(visible)
            region.addRects(paths.unlocked)
            ctx.setFillColor(ink.withAlphaComponent(0.18).cgColor)
            ctx.addPath(region)
            ctx.fillPath(using: .evenOdd)
        }
        // Ground roads cover the centre, leaving a pair of stone rails over water.
        for (width, path) in paths.bridges where path.boundingBox.intersects(visible) {
            stroke(ctx, path, ink, width + 8)
            stroke(ctx, path, paint(0xf7edd7), width + 6)
        }
        for (level, deck) in paths.decks.enumerated() {
            ctx.saveGState()
            ctx.setLineCap(.butt)
            ctx.setLineJoin(.round)
            drawPavement(in: ctx, deck: deck, level: level, visible: visible)
            ctx.restoreGState()
            guard zoom >= Self.markingZoom else { continue }
            ctx.saveGState()
            ctx.setLineCap(.butt)
            for index in deck.markings where paths.markings[index].bounds.intersects(visible) {
                let (kind, speed, path, _) = paths.markings[index]
                if kind == 7 || kind == 8 {
                    ctx.setLineDash(phase: 0, lengths: kind == 7 ? [4, 2] : [])
                    stroke(ctx, path, BusLaneMark.blue, kind == 7 ? max(0.55, 1.2 / zoom) : 0.32)
                    continue
                }
                if kind == 5 {
                    ctx.setLineDash(phase: 0, lengths: [])
                    stroke(ctx, path, ink.withAlphaComponent(0.10), CGFloat(map.laneWidth))
                    continue
                }
                let colour = speed > 30 ? UIColor.white : ink
                ctx.setLineDash(phase: 0, lengths: kind == 2 ? [2, 3] : kind == 0 ? [4, 3] : [])
                stroke(ctx, path, colour.withAlphaComponent(0.52), max(0.28, 0.75 / zoom))
            }
            ctx.restoreGState()
            for index in deck.arrows where visible.contains(paths.directions[index].point) {
                direction(ctx, paths.directions[index], zoom: zoom)
            }
        }
        for lot in paths.lots where visible.intersects(lot.bounds) {
            building(ctx, lot.plot, zoom: zoom)
        }
    }

    private func drawPavement(in ctx: CGContext, deck: MapPaths.Deck, level: Int, visible: CGRect) {
        if level > 0 {
            for road in deck.surfaces where road.bounds.intersects(visible) {
                RoadDecks.shadow(ctx, path: road.path, width: road.width, level: level,
                                 from: road.from, to: road.to)
            }
        }
        // Lay all kerbs under the pavement on their own deck. The
        // patches close bends and intersections between the strips.
        for road in deck.surfaces where road.bounds.intersects(visible) {
            stroke(ctx, road.path, ink, road.width + 3)
        }
        for patch in deck.patches where patch.path.boundingBox.intersects(visible) {
            stroke(ctx, patch.path, ink, 3)
        }
        for road in deck.surfaces where road.bounds.intersects(visible) {
            let ground = roadSurface(Int((road.startSpeed * 3.6).rounded()))
            if road.from == road.to && road.startSpeed == road.endSpeed {
                stroke(ctx, road.path, RoadDecks.color(level, ground: ground), road.width)
            } else {
                let end = roadSurface(Int((road.endSpeed * 3.6).rounded()))
                RoadDecks.gradient(ctx, path: road.path, width: road.width,
                                   start: RoadDecks.color(road.from, ground: ground),
                                   end: RoadDecks.color(road.to, ground: end))
            }
        }
        for patch in deck.patches where patch.path.boundingBox.intersects(visible) {
            let ground = roadSurface(Int((patch.speed * 3.6).rounded()))
            ctx.setFillColor(RoadDecks.color(level, ground: ground).cgColor)
            ctx.addPath(patch.path)
            ctx.fillPath()
        }
    }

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

    // A zoomed-out lot may be just a few pixels wide. Reducing the full
    // catalogue image for every single roof dominates the layer commit.
    private static let roofs: NSCache<NSString, UIImage> = {
        let cache = NSCache<NSString, UIImage>()
        cache.totalCostLimit = 8 * 1024 * 1024
        return cache
    }()

    private func roof(_ plot: Plot, scale: CGFloat) -> UIImage? {
        let name = "lot-\(plot.model)"
        guard let level = MapPaths.lotScale(scale) else { return UIImage(named: name) }
        let key = "\(name)-\(level)" as NSString
        if let image = Self.roofs.object(forKey: key) { return image }
        guard let source = UIImage(named: name) else { return nil }
        // buildings.mjs bakes each model at four points per metre.
        // Size cached art from the catalogue, independent of the save.
        let ratio = CGFloat(level) / 4
        let size = CGSize(width: source.size.width * ratio, height: source.size.height * ratio)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.preferredRange = .standard
        let image = UIGraphicsImageRenderer(size: size, format: format).image { _ in
            source.draw(in: CGRect(origin: .zero, size: size))
        }
        Self.roofs.setObject(image, forKey: key, cost: Int(size.width * size.height) * 4)
        return image
    }

    // The front faces the road. Depth runs along the facing vector.
    // Draw the same roof and entrance for the preview and the finished lot.
    func building(_ ctx: CGContext, _ plot: Plot, zoom: CGFloat, outline: UIColor? = nil) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        let image = roof(plot, scale: abs(ctx.ctm.a))
        ctx.translateBy(x: CGFloat(plot.x), y: CGFloat(plot.y))
        // Catalogue art faces down, while a facing angle of zero points right.
        ctx.rotate(by: CGFloat(plot.facing) - .pi / 2)
        let w = CGFloat(plot.width)
        let h = CGFloat(plot.depth)
        let lot = CGRect(x: -w / 2, y: -h / 2, width: w, height: h)
        image?.draw(in: lot.insetBy(dx: -1, dy: -1))
        if let outline {
            ctx.setFillColor(outline.withAlphaComponent(0.22).cgColor)
            ctx.fill(lot)
            ctx.stroke(lot, width: 4 / zoom)
            ctx.setStrokeColor(outline.cgColor)
            ctx.stroke(lot, width: 2.5 / zoom)
        }
    }

    func stroke(_ ctx: CGContext, _ path: CGPath, _ colour: UIColor, _ width: CGFloat) {
        ctx.setStrokeColor(colour.cgColor)
        ctx.setLineWidth(width)
        ctx.addPath(path)
        ctx.strokePath()
    }
}

extension MapArtwork {
    // These lines stay the same size over both the overview and the detailed map.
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
        if zoom < Self.markingZoom {
            for arrow in paths.directions where visible.contains(arrow.point) {
                direction(ctx, arrow, zoom: zoom)
            }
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
