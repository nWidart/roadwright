import UIKit

// A place where a building fits, on the map: a yellow dot, the street it needs
// in white, and its name below. The web draws it so in progress/tiles.ts.
struct LandSiteMark {
    let site: LandSite
    private let lines: [NSAttributedString]
    private let widths: [CGFloat]
    private let size: CGSize

    init(_ site: LandSite) {
        self.site = site
        let font = UIFontMetrics(forTextStyle: .caption1).scaledFont(for: .boldSystemFont(ofSize: 12), maximumPointSize: 20)
        lines = site.label.components(separatedBy: " · ").map {
            NSAttributedString(string: $0, attributes: [.font: font, .foregroundColor: UIColor.white])
        }
        let sizes = lines.map { $0.size() }
        widths = sizes.map(\.width)
        size = CGSize(width: ceil(widths.max() ?? 0), height: ceil(sizes.first?.height ?? 0))
    }

    // Draw in points, with `metre` points to a metre.
    func draw(in ctx: CGContext, metre: CGFloat, project: (CGPoint) -> CGPoint) {
        let edge = paint(0x2b3350).cgColor
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineCap(.round)
        if site.street.count == 4 {
            // An edge keeps the white line in sight on light ground.
            for (color, width) in [(edge, max(6 * metre + 3, 7)), (UIColor.white.cgColor, max(6 * metre, 4))] {
                ctx.setStrokeColor(color)
                ctx.setLineWidth(width)
                ctx.move(to: project(site.street.point(0)))
                ctx.addLine(to: project(site.street.point(2)))
                ctx.strokePath()
            }
        }
        let at = project(site.point), radius = max(10 * metre, 7)
        let dot = CGRect(x: at.x - radius, y: at.y - radius, width: 2 * radius, height: 2 * radius)
        ctx.setFillColor(paint(0xffce25).cgColor)
        ctx.fillEllipse(in: dot)
        ctx.setStrokeColor(edge)
        ctx.setLineWidth(max(2 * metre, 1.5))
        ctx.strokeEllipse(in: dot)
        let box = CGRect(x: at.x - size.width / 2 - 8, y: at.y + radius + 8,
                         width: size.width + 16, height: size.height * CGFloat(lines.count) + 8)
        ctx.setFillColor(edge)
        ctx.addPath(CGPath(roundedRect: box, cornerWidth: 8, cornerHeight: 8, transform: nil))
        ctx.fillPath()
        for (i, line) in lines.enumerated() {
            line.draw(at: CGPoint(x: at.x - widths[i] / 2, y: box.minY + 4 + CGFloat(i) * size.height))
        }
    }
}
