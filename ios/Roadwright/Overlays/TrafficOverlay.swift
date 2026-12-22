import CoreGraphics
import Foundation

// Read shapes only when a layer opens or the map changes. Keep the simulation's
// index for each path, even when a bridge has to be drawn out of order.
final class OverlayGeometry {
    struct Line {
        let width: CGFloat
        let path: CGPath

        var heights: [Float] = []

        // Express raised samples on the rotated ground plane. The same
        // transform then draws the lane width and both edges of a ramp.
        func lifted(by offset: CGVector) -> Line {
            guard offset != .zero, !heights.isEmpty else { return self }
            var points = [CGPoint]()
            path.applyWithBlock { element in
                let p = element.pointee.points[0]
                let level = CGFloat(heights[points.count])
                points.append(CGPoint(x: p.x + offset.dx * level, y: p.y + offset.dy * level))
            }
            let lifted = CGMutablePath()
            lifted.addLines(between: points)
            return Line(width: width, path: lifted)
        }

        func strokeWidth(zoom: CGFloat) -> CGFloat { max(width, 2.5 / zoom) }
    }
    let lines: [Line]
    // The lines at each level that has some.
    let decks: [Int: [Int]]

    let buildings: [Float]
    let park: UInt32?

    init(game: Game, layer: MapLayer, map: MapPaths) {
        buildings = map.snapshot.buildings
        park = layer == .mood ? game.buildingCatalogue().first { $0.name == "Park" }?.model : nil
        let levels: [Float]
        var sample = 0
        func heights(_ data: [Float], count: Int) -> [Float] {
            defer { sample += count }
            guard sample + count <= data.count else { return [] }
            let values = data[sample..<(sample + count)]
            return values.contains(where: { $0 != 0 }) ? Array(values) : []
        }
        if layer == .congestion {
            var index = 0
            let data = map.snapshot.orbit?.roadHeights ?? []
            lines = map.roads.map {
                let count = Int(map.snapshot.roads[index])
                index += 3 + count * 2
                return Line(width: $0.width, path: $0.path, heights: heights(data, count: count))
            }
            levels = game.roadLevels()
        } else if layer == .flow || layer == .usage {
            let lanes = game.trafficLanes()
            levels = lanes.levels
            var paths: [Line] = []
            var i = 0
            while i < lanes.lines.count {
                let count = Int(lanes.lines[i])
                paths.append(Line(width: 0.8 * CGFloat(lanes.width), path: lanes.lines.path(i + 1, count),
                                  heights: heights(lanes.heights, count: count)))
                i += 1 + 2 * count
            }
            lines = paths
        } else {
            lines = []
            levels = []
        }
        decks = Dictionary(grouping: levels.indices) { Int(levels[$0]) }
    }
}

struct TrafficOverlay {
    let layer: MapLayer
    let geometry: OverlayGeometry
    let groups: [Int]

    let counts: [Int]
    let filter: Int?
    var selected: Int?
    let survey: DemandSurvey?
    let freight: FreightLayer?
    // Noise and air show as a field over the ground. The plots only take
    // their colour while one group is open, or in a town with the old rules.
    let hasField: Bool

    init(game: Game, layer: MapLayer, map: MapPaths, previous: TrafficOverlay?, filter: Int?, size: CGFloat) {
        self.layer = layer
        self.filter = filter
        geometry = previous?.geometry ?? OverlayGeometry(game: game, layer: layer, map: map)
        let scale = layer.scale
        var demand: DemandSurvey?
        var supply: FreightLayer?
        switch layer {
        case .congestion: groups = game.trafficValues(layer: .congestion).map(scale.group)
        case .flow: groups = game.trafficValues(layer: .flow).map(scale.group)
        case .usage: groups = game.trafficValues(layer: .usage).map(scale.group)
        case .mood: groups = game.homeMoods().map(scale.group)
        case .access, .noise, .air:
            let values = game.plotEffects()
            let field = layer == .access ? 0 : layer == .noise ? 1 : 2
            groups = stride(from: field, to: values.count, by: 3).map { scale.group(values[$0]) }
        case .logistics:
            let data = game.freightLinks()
            supply = data
            groups = data.links.map { Int($0.state) }
        case .demand, .live:
            let workers = game.workerTrips()
            if let previous, let survey = previous.survey, survey.size == size,
                filter == previous.filter, survey.matches(workers, live: layer == .live)
            {
                demand = survey
                groups = previous.groups
            } else {
                let data = DemandSurvey(buildings: geometry.buildings, workers: workers,
                    live: layer == .live, size: size, filter: filter)
                demand = data
                groups = data.corridors.map { $0.key.band }
            }
        }
        survey = demand
        freight = supply
        hasField = layer.field != nil && game.generatedPlay()
        if let demand {
            counts = demand.counts
        } else {
            var totals = Array(repeating: 0, count: scale.bands.count)
            for group in groups where group >= 0 { totals[group] += 1 }
            counts = totals
        }
        if let previous, filter == previous.filter, let index = previous.selected {
            if let demand, let old = previous.survey {
                let key = old.corridors[index].key
                selected = demand.corridors.firstIndex { $0.key == key }
            } else if groups.indices.contains(index), groups[index] == filter, previous.freight?.links[index].sameWay(as: supply?.links[index]) ?? true {
                selected = index
            }
        }
    }

    var coversLanes: Bool { layer == .congestion || layer == .flow || layer == .usage }

    func visible(_ i: Int) -> Bool {
        groups[i] >= 0 && (filter == nil || groups[i] == filter)
    }

    private func drawRoads(_ lines: [Int], in ctx: CGContext, zoom: CGFloat, lift: CGVector) {
        let bands = layer.scale.bands
        let edge = max(0.9, 1 / zoom)
        let visible = ctx.boundingBoxOfClipPath
        func stroke(_ line: OverlayGeometry.Line, extra: CGFloat = 0) {
            ctx.setLineWidth(line.strokeWidth(zoom: zoom) + extra)
            ctx.addPath(line.path)
            ctx.strokePath()
        }
        // Outline the whole deck first. When lanes overlap at low zoom,
        // leave the slowest or busiest one visible.
        var fills = Array(repeating: [OverlayGeometry.Line](), count: bands.count)
        ctx.setStrokeColor(outline)
        for i in lines where self.visible(i) {
            let line = geometry.lines[i].lifted(by: lift)
            let radius = line.strokeWidth(zoom: zoom) / 2 + edge
            guard visible.intersects(line.path.boundingBox.insetBy(dx: -radius, dy: -radius)) else { continue }
            stroke(line, extra: 2 * edge)
            fills[groups[i]].append(line)
        }
        for i in bands.indices where !fills[i].isEmpty {
            ctx.setStrokeColor(bands[i].color)
            for line in fills[i] { stroke(line) }
        }
    }

    // Keep a selected commute's neighbourhood size fixed as the camera moves.
    func surveySize(at zoom: CGFloat) -> CGFloat {
        if let survey, selected != nil { return survey.size }
        return DemandSurvey.districtSize(zoom)
    }

    mutating func findNext(in viewport: CGSize, zoom: CGFloat, basis: CGAffineTransform = .identity,
                           lift: CGVector = .zero) -> Camera? {
        guard let filter, counts[filter] > 0 else { return nil }
        let start = (selected ?? -1) + 1
        guard let i = groups[start...].firstIndex(of: filter) ?? groups.firstIndex(of: filter) else { return nil }
        selected = i
        let box: CGRect
        if let survey {
            box = survey.corridors[i].members.values.reduce(CGRect.null) {
                $0.union(CGRect(origin: $1.at, size: .zero))
            }
        } else if let freight {
            let link = freight.links[i]
            box = CGRect(origin: link.from, size: .zero).union(CGRect(origin: link.to, size: .zero))
        } else {
            let p = position(i, lift: lift)
            return Camera(x: p.x, y: p.y, zoom: max(2, zoom))
        }
        return Self.fit(box, in: viewport, basis: basis)
    }

    static func fit(_ box: CGRect, in viewport: CGSize, basis: CGAffineTransform) -> Camera {
        let projected = box.applying(basis)
        let fit = min(viewport.width / max(1, projected.width), viewport.height / max(1, projected.height))
        return Camera(x: box.midX, y: box.midY, zoom: max(0.03, min(3, fit * 0.75)))
    }

    private func position(_ i: Int, lift: CGVector) -> CGPoint {
        if geometry.lines.isEmpty { return geometry.buildings.point(i * 6) }
        var points = [CGPoint]()
        geometry.lines[i].lifted(by: lift).path.applyWithBlock { points.append($0.pointee.points[0]) }
        let a = points[(points.count - 1) / 2], b = points[points.count / 2]
        return CGPoint(x: (a.x + b.x) / 2, y: (a.y + b.y) / 2)
    }

    // On the flat map, `decks` hide what is under them.
    func draw(in ctx: CGContext, zoom: CGFloat, lift: CGVector = .zero, decks: [FlatScene.Deck] = []) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        if let survey {
            drawDemand(survey, in: ctx, zoom: zoom)
            return
        }
        if let freight {
            ctx.drawLevels([0], under: decks) { _ in drawFreight(freight, in: ctx, zoom: zoom) }
            return
        }
        if hasField && filter == nil { return }
        if geometry.lines.isEmpty {
            ctx.drawLevels([0], under: decks) { _ in drawPlots(in: ctx, zoom: zoom) }
        } else {
            ctx.drawLevels(geometry.decks.keys.sorted(), under: decks) { drawRoads(geometry.decks[$0]!, in: ctx, zoom: zoom, lift: lift) }
        }
        if let selected {
            let at = position(selected, lift: lift)
            let ring = CGRect(origin: at, size: .zero).insetBy(dx: -16 / zoom, dy: -16 / zoom)
            ctx.setStrokeColor(outline)
            ctx.setLineWidth(5 / zoom)
            ctx.strokeEllipse(in: ring)
            ctx.setStrokeColor(CGColor(gray: 1, alpha: 1))
            ctx.setLineWidth(2 / zoom)
            ctx.strokeEllipse(in: ring)
        }
    }
}
