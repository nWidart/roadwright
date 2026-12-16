import UIKit

enum JunctionMap {
    static func controls(_ values: [Float], in ctx: CGContext, zoom: CGFloat) {
        guard zoom >= 0.85, !values.isEmpty else { return }
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -10, dy: -10)
        for i in stride(from: 0, to: values.count, by: JunctionControl.stride) {
            let control = JunctionControl(values, at: i)
            let kind = control.kind
            guard visible.contains(control.point), kind <= 7 else { continue }
            ctx.saveGState()
            ctx.translateBy(x: control.point.x, y: control.point.y)
            let size = kind < 4 ? max(2.4 / zoom, 1.15) : max(4.5 / zoom, 2.4)
            ctx.scaleBy(x: size, y: size)
            ctx.setLineWidth(0.26)
            ctx.setStrokeColor(UIColor(red: 0.17, green: 0.2, blue: 0.31, alpha: 1).cgColor)
            if kind == 7 {
                BusLaneMark.sign(in: ctx)
            } else if kind < 4 {
                let colour: UIColor = kind == 0 ? .systemRed : kind == 1 ? .systemOrange : .systemGreen
                ctx.setFillColor(colour.cgColor)
                ctx.addEllipse(in: CGRect(x: -1, y: -1, width: 2, height: 2))
                ctx.drawPath(using: .fillStroke)
                if kind == 3 {
                    ctx.setFillColor(UIColor.white.cgColor)
                    ctx.fillEllipse(in: CGRect(x: -0.44, y: -0.44, width: 0.88, height: 0.88))
                }
            } else {
                let sides = kind == 4 ? 3 : kind == 5 ? 8 : 4
                let offset = kind == 4 ? CGFloat.pi / 2 : kind == 5 ? CGFloat.pi / 8 : 0
                ctx.setFillColor((kind == 6 ? UIColor.systemYellow : UIColor.systemRed).cgColor)
                let polygon = (0..<sides).map { index in
                    let a = offset + CGFloat(index) * 2 * .pi / CGFloat(sides)
                    return CGPoint(x: cos(a), y: sin(a))
                }
                ctx.addLines(between: polygon)
                ctx.closePath()
                ctx.drawPath(using: .fillStroke)
                ctx.scaleBy(x: 0.55, y: 0.55)
                if kind == 4 {
                    ctx.setFillColor(UIColor.white.cgColor)
                    ctx.addLines(between: polygon)
                    ctx.fillPath()
                } else {
                    ctx.setStrokeColor(UIColor.white.cgColor)
                    ctx.addLines(between: polygon)
                    ctx.closePath()
                    ctx.strokePath()
                }
            }
            ctx.restoreGState()
        }
    }

    static func targets(_ points: [JunctionPoint], selected: UInt32?, in ctx: CGContext, zoom: CGFloat) {
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -18 / zoom, dy: -18 / zoom)
        for point in points {
            let p = CGPoint(x: CGFloat(point.x), y: CGFloat(point.y))
            guard visible.contains(p) else { continue }
            let active = point.node == selected
            let radius = (active ? 18 : 13) / zoom
            let ring = CGRect(origin: p, size: .zero).insetBy(dx: -radius, dy: -radius)
            ctx.setStrokeColor(UIColor(red: 0.17, green: 0.2, blue: 0.31, alpha: 1).cgColor)
            ctx.setLineWidth(5 / zoom)
            ctx.strokeEllipse(in: ring)
            ctx.setStrokeColor((active ? UIColor.white : UIColor.systemYellow).cgColor)
            ctx.setLineWidth(2.5 / zoom)
            ctx.strokeEllipse(in: ring)
        }
    }
}
