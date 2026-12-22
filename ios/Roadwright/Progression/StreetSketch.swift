import CoreGraphics

// The street that the goal card suggests, drawn as in the web game's
// progress/city.ts: dashes 12 m long and a circle at each end.
extension SuggestedStreet {
    // Give the size of a metre and of a screen point in the units of the
    // context. A town scale map still needs a line that shows.
    func draw(in ctx: CGContext, metre: CGFloat, point: CGFloat, project: (CGPoint) -> CGPoint = { $0 }) {
        let from = ends[0], to = ends[1]
        let ink = CGColor(srgbRed: 0x17 / 255, green: 0x43 / 255, blue: 0x54 / 255, alpha: 1)
        let span = max(1, hypot(to.x - from.x, to.y - from.y))
        func at(_ metres: CGFloat) -> CGPoint {
            let share = min(metres, span) / span
            return project(CGPoint(x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share))
        }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineCap(.butt)
        ctx.setStrokeColor(ink.copy(alpha: 0.8)!)
        ctx.setLineWidth(max(7 * metre, 3 * point))
        for start in stride(from: CGFloat(0), to: span, by: 20) {
            ctx.move(to: at(start))
            ctx.addLine(to: at(start + 12))
        }
        ctx.strokePath()
        let r = max(9 * metre, 6 * point)
        ctx.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
        ctx.setStrokeColor(ink)
        ctx.setLineWidth(max(3 * metre, 2 * point))
        for end in [at(0), at(span)] {
            let circle = CGRect(x: end.x - r, y: end.y - r, width: 2 * r, height: 2 * r)
            ctx.fillEllipse(in: circle)
            ctx.strokeEllipse(in: circle)
        }
    }
}
