import UIKit

enum JunctionMap {
    // From farther away, signs would hide the roads.
    static func shows(_ values: [Float], zoom: CGFloat) -> Bool { zoom >= 0.85 && !values.isEmpty }

    static func controls(_ values: [Float], in ctx: CGContext, zoom: CGFloat,
                         project: (CGPoint, Double) -> CGPoint = { point, _ in point }) {
        guard shows(values, zoom: zoom) else { return }
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -10, dy: -10)
        for i in stride(from: 0, to: values.count, by: JunctionControl.stride) {
            let control = JunctionControl(values, at: i)
            let kind = control.kind
            let position = project(control.point, Double(values[i + 4]))
            guard visible.contains(position), kind <= 7 else { continue }
            ctx.saveGState()
            ctx.translateBy(x: position.x, y: position.y)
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
                let red = paint(0xd83a3a).cgColor
                ctx.setFillColor(kind == 6 ? UIColor.systemYellow.cgColor : red)
                let polygon = (0..<sides).map { index in
                    let a = offset + CGFloat(index) * 2 * .pi / CGFloat(sides)
                    return CGPoint(x: cos(a), y: sin(a))
                }
                if kind == 4 {
                    // White with a red rim, like the sign beside the road.
                    ctx.setFillColor(UIColor.white.cgColor)
                    ctx.setStrokeColor(red)
                    ctx.setLineWidth(0.45)
                }
                ctx.addLines(between: polygon)
                ctx.closePath()
                ctx.drawPath(using: .fillStroke)
                if kind != 4 {
                    ctx.scaleBy(x: 0.55, y: 0.55)
                    ctx.setStrokeColor(UIColor.white.cgColor)
                    ctx.addLines(between: polygon)
                    ctx.closePath()
                    ctx.strokePath()
                }
            }
            ctx.restoreGState()
        }
    }

    static func targets(_ points: [JunctionPoint], selected: UInt32?, in ctx: CGContext, zoom: CGFloat,
                        project: (CGPoint, Double) -> CGPoint = { point, _ in point }) {
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -18 / zoom, dy: -18 / zoom)
        for point in points {
            let p = project(CGPoint(x: CGFloat(point.x), y: CGFloat(point.y)), Double(point.level))
            guard visible.contains(p) else { continue }
            let active = point.node == selected
            MapHighlight.ring(ctx, at: p, radius: active ? 18 : 13,
                              color: active ? .white : .systemYellow, zoom: zoom)
        }
    }
}
