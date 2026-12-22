import CoreGraphics
import Foundation
import ImageIO

// The web map's own colours, shapes and pictures, as ios/map-art.mjs writes
// them down in MapArt. Nothing here changes after loading, so any thread
// may paint with it. docs/native-handoff.md explains the files.
final class FlatArt: @unchecked Sendable {
    static let shared: FlatArt = {
        do {
            return try FlatArt(folder: Bundle.main.bundleURL.appendingPathComponent("MapArt"))
        } catch {
            // The build script checks these files, so the app never ships without them.
            fatalError("The map art is missing or damaged: \(error)")
        }
    }()

    static func colour(_ rgb: Int, alpha: CGFloat = 1) -> CGColor {
        CGColor(srgbRed: CGFloat(rgb >> 16 & 255) / 255, green: CGFloat(rgb >> 8 & 255) / 255,
                blue: CGFloat(rgb & 255) / 255, alpha: alpha)
    }

    // Known before the files are read, for the first frame.
    static let grass = colour(0xa8d279)

    // The colours that depend on the town. The rest are in the coats.
    struct Colours: Decodable {
        let INK, PAPER, CLOSED, BRIDGE, PILLAR, REFUSED, MEETS: Int
    }

    struct Layer {
        let near, far: CGImage
        let metres: CGFloat
        let low: CGFloat
        let from, to: CGFloat

        func alpha(at zoom: CGFloat) -> CGFloat {
            let t = min(1, max(0, (zoom - from) / (to - from)))
            return low + (1 - low) * t * t * (3 - 2 * t)
        }
    }

    struct Ground {
        let colour: CGColor?
        let layers: [Layer]
    }

    // A filled or stroked group of shapes, in metres round 0, 0.
    struct Coat {
        let path: CGPath
        let fill: CGColor?
        let stroke: CGColor?
        let width: CGFloat
        let offset: CGPoint
        let turns: Bool
        // The largest side. A coat smaller than half a pixel adds nothing.
        let size: CGFloat
    }

    struct Surface {
        let kmh: Int
        let colour: CGColor
        let light: Bool
        // The colour on the ground and at each level, 0xRRGGBB.
        let levels: [Int]
    }

    struct Marking {
        let kind: Int
        let light: Bool
        let colour: CGColor
        let width: CGFloat
        let cap: CGLineCap
        let join: CGLineJoin
        let dash: [CGFloat]
        let phase: CGFloat
    }

    struct Vehicle {
        let length, width: CGFloat
        let looks: [(far: CGColor, coats: [Coat])]
    }

    struct Shelter {
        let shownFrom, leastWidth: CGFloat
        let coats: [Coat]
        let people: [[Coat]]
    }

    let colours: Colours
    let ink, paper: CGColor
    let grounds: [String: Ground]
    let kerb: CGFloat
    let farKerb: FarKerb
    let surfaces: [Surface]
    let markings: [Marking]
    let trees: [[Coat]]
    let detailFrom: CGFloat
    let vehicles: [Vehicle]
    let shelter: Shelter
    let lots: [[FlatLot]]

    init(folder: URL) throws {
        func read<T: Decodable>(_ type: T.Type, _ name: String) throws -> T {
            try JSONDecoder().decode(type, from: Data(contentsOf: folder.appendingPathComponent(name)))
        }
        func picture(_ name: String) throws -> CGImage {
            let url = folder.appendingPathComponent(name) as CFURL
            guard let source = CGImageSourceCreateWithURL(url, nil),
                  let image = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)
            else { throw CocoaError(.fileReadCorruptFile) }
            return image
        }
        let file = try read(ArtFile.self, "art.json")
        colours = file.colours
        ink = Self.colour(colours.INK)
        paper = Self.colour(colours.PAPER)
        grounds = try file.ground.mapValues { ground in
            Ground(colour: ground.colour.map { Self.colour($0) }, layers: try ground.layers.map { layer in
                let near = try picture(layer.file)
                return Layer(near: near, far: try layer.far.map(picture) ?? near, metres: layer.metres,
                             low: layer.low, from: layer.fade[0], to: layer.fade[1])
            })
        }
        kerb = file.roads.kerb
        farKerb = file.roads.farKerb
        surfaces = file.roads.surfaces.map {
            Surface(kmh: $0.kmh, colour: Self.colour($0.colour), light: $0.ink == file.colours.PAPER,
                    levels: [$0.colour] + $0.raised)
        }
        markings = file.roads.markings.map { line in
            let dash = line.dash ?? []
            // Core Graphics starts inside the pattern, the web after a gap.
            let phase = dash.isEmpty ? 0 : dash.reduce(0, +) - (line.start ?? 0)
            return Marking(kind: line.kind, light: line.light, colour: Self.colour(line.colour, alpha: line.alpha),
                           width: line.width, cap: line.cap == "round" ? .round : .butt,
                           join: line.join == "round" ? .round : .miter, dash: dash, phase: phase)
        }
        trees = file.trees.map { $0.coats.map(\.coat) }
        detailFrom = file.vehicles.detailFrom
        vehicles = file.vehicles.kinds.map { kind in
            Vehicle(length: kind.length, width: kind.width,
                    looks: kind.looks.map { (Self.colour($0.far), $0.coats.map(\.coat)) })
        }
        shelter = Shelter(shownFrom: file.shelters.shownFrom, leastWidth: file.shelters.leastWidth,
                          coats: file.shelters.coats.map(\.coat), people: file.shelters.people.map { $0.map(\.coat) })
        lots = try read([LotFile].self, "lots.json").map { $0.plots.map(FlatLot.init) }
        guard !surfaces.isEmpty, !vehicles.isEmpty, lots.allSatisfy({ !$0.isEmpty }),
              ["grass", "field", "water", "asphalt"].allSatisfy({ grounds[$0] != nil })
        else { throw CocoaError(.fileReadCorruptFile) }
    }

    func surface(_ metresPerSecond: Float) -> Surface { surfaces[surfaceIndex(metresPerSecond)] }

    // The cases of `roadColour` in app/src/theme.ts. A road of an old town at
    // another speed, such as 100 km/h, looks like a street or an avenue.
    func surfaceIndex(_ metresPerSecond: Float) -> Int {
        let kmh = Int((metresPerSecond * 3.6).rounded())
        let like = [120, 90, 70].contains(kmh) ? kmh : metresPerSecond >= 12 ? 50 : 30
        return surfaces.firstIndex { $0.kmh == like } ?? 0
    }

    // Farms, mines and harbours have smaller plots on tight land. Keep the
    // drive at its real size, and only stretch a plot of an unknown size.
    func lot(model: Int, width: CGFloat, depth: CGFloat) -> (lot: FlatLot, scale: CGSize) {
        func apart(_ lot: FlatLot) -> CGFloat { abs(lot.width - width) + abs(lot.depth - depth) }
        let plots = lots[model]
        let lot = plots.min { apart($0) < apart($1) }!
        return (lot, apart(lot) < 0.01 ? CGSize(width: 1, height: 1)
            : CGSize(width: width / lot.width, height: depth / lot.depth))
    }
}

// One size of plot and every look a building on it can have.
struct FlatLot {
    struct Fill {
        let path: CGPath
        // One colour, or five from the shade to the sun.
        let colours: [CGColor]
        enum Light { case none, front, side }
        let light: Light
        let fall: CGPoint?
        let size: CGFloat
    }

    struct Look {
        let fills: [Fill]
        let bays: [CGPoint]
        let heading: CGFloat
        let loading: CGPoint?
        let loadingHeading: CGFloat
    }

    let width, depth: CGFloat
    let looks: [Look]
    let seeds: [Int]

    func look(_ look: LotLook) -> Look { looks[seeds[Int(look.seed)]] }
}

struct FarKerb: Decodable {
    let width, none, full: CGFloat

    func alpha(at zoom: CGFloat) -> CGFloat { min(1, max(0, (none - zoom) / (none - full))) }
}

private struct ArtFile: Decodable {
    struct Ground: Decodable {
        struct Layer: Decodable {
            let file: String
            let far: String?
            let metres, low: CGFloat
            let fade: [CGFloat]
        }
        let colour: Int?
        let layers: [Layer]
    }

    struct Roads: Decodable {
        struct Surface: Decodable {
            let kmh, colour, ink: Int
            let raised: [Int]
        }
        struct Marking: Decodable {
            let kind: Int
            let light: Bool
            let colour: Int
            let alpha, width: CGFloat
            let cap, join: String
            let dash: [CGFloat]?
            let start: CGFloat?
        }
        let kerb: CGFloat
        let farKerb: FarKerb
        let surfaces: [Surface]
        let markings: [Marking]
    }

    struct Tree: Decodable { let coats: [CoatFile] }

    struct Vehicles: Decodable {
        struct Kind: Decodable {
            struct Look: Decodable {
                let far: Int
                let coats: [CoatFile]
            }
            let length, width: CGFloat
            let looks: [Look]
        }
        let detailFrom: CGFloat
        let kinds: [Kind]
    }

    struct Shelters: Decodable {
        let shownFrom, leastWidth: CGFloat
        let coats: [CoatFile]
        let people: [[CoatFile]]
    }

    let colours: FlatArt.Colours
    let ground: [String: Ground]
    let roads: Roads
    let trees: [Tree]
    let vehicles: Vehicles
    let shelters: Shelters
}

private struct CoatFile: Decodable {
    struct Shape: Decodable {
        let box, oval, poly: [CGFloat]?
        let round: CGFloat?
    }
    let fill, stroke: Int?
    let alpha: CGFloat
    let width, x, y: CGFloat?
    let shapes: [Shape]

    var coat: FlatArt.Coat {
        let path = CGMutablePath()
        for shape in shapes {
            if let b = shape.box {
                let box = CGRect(x: b[0], y: b[1], width: b[2], height: b[3])
                let r = min(shape.round ?? 0, b[2] / 2, b[3] / 2)
                path.addPath(CGPath(roundedRect: box, cornerWidth: r, cornerHeight: r, transform: nil))
            } else if let o = shape.oval {
                path.addEllipse(in: CGRect(x: o[0] - o[2], y: o[1] - o[3], width: 2 * o[2], height: 2 * o[3]))
            } else if let points = shape.poly {
                path.addOutline(points)
            }
        }
        let box = path.boundingBoxOfPath
        return FlatArt.Coat(
            path: path, fill: fill.map { FlatArt.colour($0, alpha: alpha) },
            stroke: stroke.map { FlatArt.colour($0, alpha: alpha) }, width: width ?? 0,
            offset: CGPoint(x: x ?? 0, y: y ?? 0), turns: shapes.first?.poly != nil,
            size: max(box.width, box.height))
    }
}

private struct LotFile: Decodable {
    struct Plot: Decodable {
        struct Look: Decodable {
            struct Fill: Decodable {
                let colour: Int?
                let front, side: [Int]?
                let alpha: CGFloat
                let fall: [CGFloat]?
                let polygons: [[CGFloat]]
            }
            let fills: [Fill]
            let bays: [[CGFloat]]
            let heading: CGFloat
            let loading: [CGFloat]?
            let loadingHeading: CGFloat?
        }
        let width, depth: CGFloat
        let seeds: [Int]
        let looks: [Look]
    }
    let plots: [Plot]
}

private extension FlatLot {
    init(_ file: LotFile.Plot) {
        width = file.width
        depth = file.depth
        seeds = file.seeds
        looks = file.looks.map { look in
            Look(fills: look.fills.map(Fill.init), bays: look.bays.map { CGPoint(x: $0[0], y: $0[1]) },
                 heading: look.heading, loading: look.loading.map { CGPoint(x: $0[0], y: $0[1]) },
                 loadingHeading: look.loadingHeading ?? look.heading)
        }
    }
}

private extension FlatLot.Fill {
    init(_ file: LotFile.Plot.Look.Fill) {
        let path = CGMutablePath()
        var size: CGFloat = 0
        for polygon in file.polygons {
            if polygon.count == 3 {
                let r = polygon[2]
                path.addEllipse(in: CGRect(around: CGPoint(x: polygon[0], y: polygon[1]), r))
                size = max(size, 2 * r)
            } else {
                path.addOutline(polygon)
                let across = [0, 1].map { axis in
                    let values = stride(from: axis, to: polygon.count, by: 2).map { polygon[$0] }
                    return values.max()! - values.min()!
                }
                // A thin line shows by its length, but hardly by its width.
                size = max(size, min(across[0], across[1]))
            }
        }
        self.path = path
        self.size = size
        light = file.front != nil ? .front : file.side != nil ? .side : .none
        colours = (file.front ?? file.side ?? [file.colour ?? 0]).map { FlatArt.colour($0, alpha: file.alpha) }
        fall = file.fall.map { CGPoint(x: $0[0], y: $0[1]) }
    }
}

extension CGMutablePath {
    // A closed outline of x, y pairs.
    func addOutline(_ points: [CGFloat]) {
        for i in stride(from: 0, to: points.count - 1, by: 2) {
            let p = CGPoint(x: points[i], y: points[i + 1])
            if i == 0 { move(to: p) } else { addLine(to: p) }
        }
        closeSubpath()
    }
}
