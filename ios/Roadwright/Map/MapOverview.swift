import UIKit

// The overview covers the whole town. Two sharper images cover recent
// camera positions without allocating a town-sized bitmap at each zoom.
@MainActor
final class MapOverview: UIView {
    private let photo = UIImageView()

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        clipsToBounds = true
        isHidden = true
        addSubview(photo)
        NotificationCenter.default.addObserver(self, selector: #selector(discardDetails),
            name: UIApplication.didReceiveMemoryWarningNotification, object: nil)
    }

    required init?(coder: NSCoder) { nil }

    private struct Layer {
        let region: MapImageRegion
        let image: UIImage
    }

    private static let queue = DispatchQueue(label: "Roadwright.overview", qos: .userInitiated)
    private weak var source: MapPaths?
    private var base: Layer?
    private var details: [Layer] = []
    private var pending: MapImageRegion?
    private var work: DispatchWorkItem?
    var onReady: (() -> Void)?

    private func prepare(_ paths: MapPaths?) {
        guard source !== paths else { return }
        source = paths
        photo.image = nil
        base = nil
        discardDetails()
        guard let paths else { return }
        Self.queue.async { [weak self, weak paths] in
            guard self != nil, let paths else { return }
            let region = paths.overview
            let image = Self.render(region, paths: paths)
            DispatchQueue.main.async { [weak self] in
                guard let self, source === paths else { return }
                base = Layer(region: region, image: image)
                onReady?()
            }
        }
    }

    @objc private func discardDetails() {
        cancelRequest()
        details.removeAll()
    }

    private func cancelRequest() {
        work?.cancel()
        work = nil
        pending = nil
    }

    private func request(_ region: MapImageRegion, paths: MapPaths) {
        cancelRequest()
        pending = region
        let job = DispatchWorkItem { [weak self, weak paths] in
            guard self != nil, let paths else { return }
            let image = Self.render(region, paths: paths)
            DispatchQueue.main.async { [weak self] in
                guard let self, source === paths, pending == region else { return }
                pending = nil
                work = nil
                details.insert(Layer(region: region, image: image), at: 0)
                if details.count > 2 { details.removeLast() }
                onReady?()
            }
        }
        // During a pinch, reuse the best available layer. Refine the view
        // once it settles instead of queuing a render for every touch.
        work = job
        Self.queue.asyncAfter(deadline: .now() + .milliseconds(65), execute: job)
    }

    nonisolated private static func render(_ region: MapImageRegion, paths: MapPaths) -> UIImage {
        let world = region.world
        let pixels = region.pixels
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = true
        format.preferredRange = .standard
        return UIGraphicsImageRenderer(size: pixels, format: format).image { output in
            MapArtwork.grass.setFill()
            output.fill(CGRect(origin: .zero, size: pixels))
            let ctx = output.cgContext
            ctx.scaleBy(x: pixels.width / world.width, y: pixels.height / world.height)
            ctx.translateBy(x: -world.minX, y: -world.minY)
            ctx.setLineCap(.round)
            ctx.setLineJoin(.round)
            MapArtwork().draw(in: ctx, paths: paths, zoom: 0)
        }
    }

    private func hideMap() {
        cancelRequest()
        isHidden = true
        photo.image = nil
    }

    // Core Animation moves the image with the camera. Drawing a scaled
    // town bitmap into a new graphics context on every pinch is costly.
    func update(_ paths: MapPaths?, camera: Camera, screenScale: CGFloat) {
        prepare(paths)
        guard let paths, let base, !bounds.isEmpty, camera.zoom < MapArtwork.markingZoom else {
            hideMap()
            return
        }
        let world = base.region.world
        let scale = camera.zoom * screenScale
        let center = CGPoint(x: bounds.midX, y: bounds.midY)
        let view = CGRect(origin: camera.world(.zero, center: center),
                          size: CGSize(width: bounds.width / camera.zoom, height: bounds.height / camera.zoom))
        let visible = view.intersection(world)
        let selected: Layer
        if visible.isEmpty || base.region.covers(visible, scale: scale) {
            selected = base
            cancelRequest()
        } else if let sharp = details.first(where: { $0.region.covers(visible, scale: scale) }) {
            selected = sharp
            cancelRequest()
        } else {
            if pending?.covers(visible, scale: scale) != true {
                guard let crop = MapImageRegion.detail(in: world, visible: visible, scale: scale) else {
                    hideMap()
                    return
                }
                request(crop, paths: paths)
            }
            selected = details.first { $0.region.world.contains(visible) } ?? base
        }
        let rect = selected.region.world
        isHidden = false
        backgroundColor = paths.snapshot.tiles[0] == 1 ? paint(0x2b3350).withAlphaComponent(0.18) : .clear
        if photo.image !== selected.image { photo.image = selected.image }
        photo.frame = CGRect(x: (rect.minX - view.minX) * camera.zoom, y: (rect.minY - view.minY) * camera.zoom,
                             width: rect.width * camera.zoom, height: rect.height * camera.zoom)
    }

    // Frozen editing backdrops and the magnifier need a sharp image immediately.
    func draw(in ctx: CGContext, paths: MapPaths, zoom: CGFloat, scale: CGFloat) -> Bool {
        guard paths === source, let base, zoom < MapArtwork.markingZoom else { return false }
        let visible = ctx.boundingBoxOfClipPath.intersection(base.region.world)
        guard let layer = ([base] + details).first(where: { visible.isEmpty || $0.region.covers(visible, scale: scale) })
        else { return false }
        ctx.saveGState()
        if paths.snapshot.tiles[0] == 1 {
            ctx.setFillColor(paint(0x2b3350).withAlphaComponent(0.18).cgColor)
            ctx.fill(ctx.boundingBoxOfClipPath)
        }
        ctx.interpolationQuality = .low
        layer.image.draw(in: layer.region.world)
        ctx.restoreGState()
        return true
    }
}
