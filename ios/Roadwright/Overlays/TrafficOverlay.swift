import CoreGraphics

struct TrafficScale {
    struct Band {
        let lower: Float
        let rgb: Int
        let label: String

        var color: CGColor {
            CGColor(srgbRed: CGFloat(rgb >> 16) / 255, green: CGFloat(rgb >> 8 & 255) / 255,
                blue: CGFloat(rgb & 255) / 255, alpha: 1)
        }
    }
    let bands: [Band]

    func group(_ value: Float) -> Int {
        bands.lastIndex { value >= $0.lower } ?? 0
    }

    private static let colours = [0x8fe07a, 0xdcea5c, 0xffd43b, 0xff9530, 0xee4a3c, 0xa3215a]

    private static func ranges(_ lower: [Float]) -> TrafficScale {
        let labels = lower.map { $0.formatted() }
        return TrafficScale(bands: lower.indices.map { i in
            let label: String
            if i == 0 { label = "<" + labels[1] }
            else if i == lower.count - 1 { label = "≥" + labels[i] }
            else { label = labels[i] + "–" + labels[i + 1] }
            return Band(lower: lower[i], rgb: colours[i], label: label)
        })
    }

    static let congestion = ranges([0, 1.25, 1.6, 2.2, 3, 5])
    static let flow = ranges([0, 6, 12, 20, 35, 60])
    static let usage = TrafficScale(bands: [
        Band(lower: 0, rgb: 0xadb5bd, label: "Empty"),
        Band(lower: 1, rgb: 0x4dabf7, label: "1–2"),
        Band(lower: 3, rgb: 0x845ef7, label: "3–5"),
        Band(lower: 6, rgb: 0xf06595, label: "6+"),
    ])
}

extension TrafficLayer {
    var scale: TrafficScale {
        switch self {
        case .congestion: .congestion
        case .flow: .flow
        case .usage: .usage
        }
    }
}

// Read shapes only when a layer opens or the map changes. Keep the simulation's
// index for each path, even when a bridge has to be drawn out of order.
final class OverlayGeometry {
    struct Line {
        let width: CGFloat
        let path: CGPath

        func strokeWidth(zoom: CGFloat) -> CGFloat { max(width, 2.5 / zoom) }
    }
    let lines: [Line]
    let decks: [[Int]]

    init(game: Game, layer: TrafficLayer, map: MapPaths) {
        let levels: [Float]
        if layer == .congestion {
            lines = map.roads.map { Line(width: $0.width, path: $0.path) }
            levels = game.roadLevels()
        } else {
            let lanes = game.trafficLanes()
            levels = lanes.levels
            var paths: [Line] = []
            var i = 0
            while i < lanes.lines.count {
                let count = Int(lanes.lines[i])
                paths.append(Line(width: 0.8 * CGFloat(lanes.width), path: lanes.lines.path(i + 1, count)))
                i += 1 + 2 * count
            }
            lines = paths
        }
        let grouped = Dictionary(grouping: levels.indices) { levels[$0] }
        decks = grouped.sorted { $0.key < $1.key }.map(\.value)
    }
}

struct TrafficOverlay {
    let layer: TrafficLayer
    let geometry: OverlayGeometry
    let groups: [Int]

    init(game: Game, layer: TrafficLayer, map: MapPaths, previous: TrafficOverlay?) {
        self.layer = layer
        geometry = previous?.geometry ?? OverlayGeometry(game: game, layer: layer, map: map)
        groups = game.trafficValues(layer: layer).map(layer.scale.group)
    }

    func draw(in ctx: CGContext, zoom: CGFloat) {
        let bands = layer.scale.bands
        let edge = max(0.9, 1 / zoom)
        let visible = ctx.boundingBoxOfClipPath
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        func stroke(_ line: OverlayGeometry.Line, extra: CGFloat = 0) {
            ctx.setLineWidth(line.strokeWidth(zoom: zoom) + extra)
            ctx.addPath(line.path)
            ctx.strokePath()
        }
        // Outline the whole deck first. When lanes overlap at low zoom,
        // leave the slowest or busiest one visible.
        for deck in geometry.decks {
            var fills = Array(repeating: [OverlayGeometry.Line](), count: bands.count)
            ctx.setStrokeColor(CGColor(srgbRed: 0.17, green: 0.2, blue: 0.31, alpha: 1))
            for i in deck {
                let line = geometry.lines[i]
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
    }
}
