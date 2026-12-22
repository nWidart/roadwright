import UIKit

private let airColour = paint(0xf2695c).cgColor
private let noiseColour = paint(0xa64df0).cgColor

extension BuildingSite {
    // How far the building reaches from here, and what reaches it. With the
    // field of noise and air under the plot, only thin circles for its limits
    // stay. An open noise or air layer leaves out the other one.
    func drawSurroundings(in ctx: CGContext, zoom: CGFloat, overField: Bool, layer: MapLayer?) {
        guard let plot else { return }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        guard overField else {
            drawInfluences(in: ctx, zoom: zoom)
            if reach > 0 { drawReach(of: plot, in: ctx, zoom: zoom) }
            return
        }
        ctx.setLineWidth(1.5 / zoom)
        for limit in shownReach(layer) {
            ctx.setStrokeColor(limit.noise ? noiseColour : airColour)
            ctx.setAlpha(0.9)
            ctx.setLineDash(phase: 0, lengths: limit.noise ? [5 / zoom, 6 / zoom] : [])
            ctx.strokeEllipse(in: circle(plot.x, plot.y, limit.radius))
        }
    }

    private func circle(_ x: Float, _ y: Float, _ radius: Float) -> CGRect {
        CGRect(x: CGFloat(x), y: CGFloat(y), width: 0, height: 0).insetBy(dx: -CGFloat(radius), dy: -CGFloat(radius))
    }

    private func drawReach(of plot: Plot, in ctx: CGContext, zoom: CGFloat) {
        let area = circle(plot.x, plot.y, reach)
        ctx.setFillColor(paint(allowed ? 0x2cc686 : 0xf24b44).withAlphaComponent(0.12).cgColor)
        ctx.fillEllipse(in: area)
        ctx.setAlpha(1)
        ctx.setLineDash(phase: 0, lengths: [])
        ctx.setLineWidth(1.5 / zoom)
        ctx.setStrokeColor(paint(0x2b3350).withAlphaComponent(0.6).cgColor)
        ctx.strokeEllipse(in: area)
    }

    // All rings are in map metres. Keep strokes legible in the magnifier too.
    private func drawInfluences(in ctx: CGContext, zoom: CGFloat) {
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -2 / zoom, dy: -2 / zoom)
        ctx.setLineWidth(2 / zoom)
        for source in sources {
            let rect = circle(source.x, source.y, source.radius)
            guard visible.intersects(rect) else { continue }
            ctx.setAlpha(source.active ? 0.95 : 0.45)
            ctx.setLineDash(phase: 0, lengths: source.noise ? [5 / zoom, 6 / zoom] : [])
            ctx.setStrokeColor(source.noise ? noiseColour : airColour)
            ctx.strokeEllipse(in: rect)
        }
    }
}
