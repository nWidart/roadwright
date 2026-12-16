import UIKit

// At town scale the whole map fits in a single image. Draw its static
// features once. Keep the camera, traffic, overlays and tools live.
@MainActor
final class MapOverview {
    private static let queue = DispatchQueue(label: "Roadwright.overview", qos: .userInitiated)
    private weak var source: MapPaths?
    private var ready: (world: CGRect, image: UIImage)?

    func prepare(_ paths: MapPaths?) {
        guard source !== paths else { return }
        source = paths
        ready = nil
        guard let paths else { return }
        Self.queue.async { [weak self, weak paths] in
            guard self != nil, let paths else { return }
            let (world, pixels) = paths.overview
            let format = UIGraphicsImageRendererFormat()
            format.scale = 1
            format.opaque = true
            format.preferredRange = .standard
            let image = UIGraphicsImageRenderer(size: pixels, format: format).image { output in
                MapArtwork.grass.setFill()
                output.fill(CGRect(origin: .zero, size: pixels))
                let ctx = output.cgContext
                ctx.scaleBy(x: pixels.width / world.width, y: pixels.height / world.height)
                ctx.translateBy(x: -world.minX, y: -world.minY)
                ctx.setLineCap(.round)
                ctx.setLineJoin(.round)
                MapArtwork().draw(in: ctx, paths: paths, zoom: 0)
            }
            DispatchQueue.main.async { [weak self] in
                guard let self, source === paths else { return }
                ready = (world, image)
            }
        }
    }

    func draw(in ctx: CGContext, paths: MapPaths, scale: CGFloat) -> Bool {
        guard paths === source, let (world, image) = ready,
              world.width * scale <= image.size.width, world.height * scale <= image.size.height
        else { return false }
        ctx.saveGState()
        if paths.snapshot.tiles[0] == 1 {
            ctx.setFillColor(paint(0x2b3350).withAlphaComponent(0.18).cgColor)
            ctx.fill(ctx.boundingBoxOfClipPath)
        }
        ctx.interpolationQuality = .low
        image.draw(in: world)
        ctx.restoreGState()
        return true
    }
}
