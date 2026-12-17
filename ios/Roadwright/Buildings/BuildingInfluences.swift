import UIKit

extension BuildingSite {
    // All rings are in map metres. Keep strokes legible in the magnifier too.
    func drawInfluences(in ctx: CGContext, zoom: CGFloat) {
        guard !sources.isEmpty else { return }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -2 / zoom, dy: -2 / zoom)
        let air = paint(0xf2695c).cgColor
        let noise = paint(0xa64df0).cgColor
        ctx.setLineWidth(2 / zoom)
        for source in sources {
            let center = CGPoint(x: CGFloat(source.x), y: CGFloat(source.y))
            let r = CGFloat(source.radius)
            let rect = CGRect(origin: center, size: .zero).insetBy(dx: -r, dy: -r)
            guard visible.intersects(rect) else { continue }
            ctx.setAlpha(source.active ? 0.95 : 0.45)
            ctx.setLineDash(phase: 0, lengths: source.noise ? [5 / zoom, 6 / zoom] : [])
            ctx.setStrokeColor(source.noise ? noise : air)
            ctx.strokeEllipse(in: rect)
        }
    }
}
