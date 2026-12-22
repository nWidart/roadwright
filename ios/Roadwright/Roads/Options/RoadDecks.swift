import UIKit

enum RoadDecks {
    static func color(_ level: Int, ground: UIColor) -> UIColor {
        switch level {
        case 1: paint(0x85d7ff)
        case 2: paint(0xc3acff)
        default: ground
        }
    }

    static func guides(_ lines: [Float], in ctx: CGContext, zoom: CGFloat) {
        guard !lines.isEmpty else { return }
        ctx.saveGState()
        ctx.setLineDash(phase: 0, lengths: [5 / zoom, 4 / zoom])
        ctx.setLineWidth(1.5 / zoom)
        ctx.setStrokeColor(paint(0x2b3350).withAlphaComponent(0.65).cgColor)
        for i in stride(from: 0, to: lines.count, by: 4) {
            ctx.move(to: lines.point(i))
            ctx.addLine(to: lines.point(i + 2))
        }
        ctx.strokePath()
        ctx.restoreGState()
    }

    static func crossings(_ marks: [Float], in ctx: CGContext, zoom: CGFloat) {
        for i in stride(from: 0, to: marks.count, by: 3) {
            let kind = marks[i + 2]
            guard kind >= 3 else { continue }
            let point = marks.point(i)
            ctx.saveGState()
            ctx.translateBy(x: point.x, y: point.y)
            ctx.scaleBy(x: 1 / zoom, y: 1 / zoom)
            ctx.setLineWidth(2)
            ctx.setStrokeColor(paint(0x2b3350).cgColor)
            if kind == 5 {
                // A bridge symbol, distinct from a connected junction.
                ctx.setFillColor(paint(0x85d7ff).cgColor)
                ctx.addPath(CGPath(roundedRect: CGRect(x: -8, y: -7, width: 16, height: 14),
                                   cornerWidth: 3, cornerHeight: 3, transform: nil))
                ctx.drawPath(using: .fillStroke)
                ctx.strokeLineSegments(between: [CGPoint(x: -5, y: -2), CGPoint(x: 5, y: -2),
                    CGPoint(x: -3, y: -2), CGPoint(x: -3, y: 3), CGPoint(x: 3, y: -2), CGPoint(x: 3, y: 3)])
            } else {
                ctx.setFillColor(paint(kind == 4 ? 0xde4946 : 0xffffff).cgColor)
                ctx.addEllipse(in: CGRect(x: -5, y: -5, width: 10, height: 10))
                ctx.drawPath(using: .fillStroke)
            }
            ctx.restoreGState()
        }
    }
}
