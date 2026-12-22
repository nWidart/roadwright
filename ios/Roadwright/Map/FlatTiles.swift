import CoreGraphics
import Foundation

// The flat map is kept as square pictures. While the camera pans, Core
// Animation only moves them. This says which squares a view needs.
struct FlatGrid: Equatable, Sendable {
    struct Tile: Hashable, Sendable { let x, y: Int }

    // Points and pixels for each metre.
    let zoom, scale: CGFloat
    var side = 512

    private var metres: CGFloat { CGFloat(side) / scale }

    func area(_ tile: Tile) -> CGRect {
        CGRect(x: CGFloat(tile.x) * metres, y: CGFloat(tile.y) * metres, width: metres, height: metres)
    }

    // The tiles that show any of an area, those near its middle first.
    func tiles(covering area: CGRect, margin: Int = 0) -> [Tile] {
        guard !area.isEmpty, !area.isNull else { return [] }
        let xs = Int(floor(area.minX / metres)) - margin...Int(ceil(area.maxX / metres)) - 1 + margin
        let ys = Int(floor(area.minY / metres)) - margin...Int(ceil(area.maxY / metres)) - 1 + margin
        func away(_ tile: Tile) -> CGFloat {
            let box = self.area(tile)
            return hypot(box.midX - area.midX, box.midY - area.midY)
        }
        return ys.flatMap { y in xs.map { Tile(x: $0, y: y) } }.sorted { away($0) < away($1) }
    }

    func paint(_ tile: Tile, scene: FlatScene, art: FlatArt = .shared) -> CGImage? {
        guard let ctx = CGContext(data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
        else { return nil }
        let area = area(tile)
        ctx.translateBy(x: 0, y: CGFloat(side))
        ctx.scaleBy(x: scale, y: -scale)
        ctx.translateBy(x: -area.minX, y: -area.minY)
        FlatPainter(ctx, zoom: zoom, scale: scale, art: art).paint(scene, in: area)
        return ctx.makeImage()
    }

    // Grass and fine detail change slowly with the zoom, so a picture that is
    // a little too large or too small will do until the fingers rest.
    func serves(_ wanted: FlatGrid) -> Bool { (0.6...1.6).contains(wanted.scale / scale) }
}

// The whole town at one modest sharpness. It is always there, so a fast pan
// or pinch never meets an empty map.
extension MapPaths {
    func flatBase(screenScale: CGFloat) -> (grid: FlatGrid, area: CGRect) {
        let area = overview
        let scale = min(1, 2560 / max(area.width, area.height))
        return (FlatGrid(zoom: scale / screenScale, scale: scale), area)
    }
}
