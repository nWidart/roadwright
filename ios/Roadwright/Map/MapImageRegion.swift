import CoreGraphics
import Foundation

// Each detail image has the same pixel budget as the whole-town overview.
struct MapImageRegion: Equatable, Sendable {
    static let side: CGFloat = 2560
    let world: CGRect
    let pixels: CGSize

    func covers(_ rect: CGRect, scale: CGFloat) -> Bool {
        world.contains(rect) && world.width * scale <= pixels.width && world.height * scale <= pixels.height
    }

    static func detail(in world: CGRect, visible: CGRect, scale: CGFloat) -> Self? {
        let area = visible.intersection(world)
        guard !area.isEmpty else { return nil }
        // Split spare pixels between room to pan and room to zoom in.
        // Leave one pixel per side for rounding the bitmap dimensions up.
        let room = (side - 1) / sqrt(area.width * area.height * scale * scale)
        guard room >= 1 else { return nil }
        let factor = min(1.25, sqrt(room))
        let extra = (factor - 1) / 2
        let crop = area.insetBy(dx: -area.width * extra, dy: -area.height * extra).intersection(world)
        let pixels = CGSize(width: ceil(crop.width * scale * factor), height: ceil(crop.height * scale * factor))
        guard pixels.width * pixels.height <= side * side else { return nil }
        return Self(world: crop, pixels: pixels)
    }
}
