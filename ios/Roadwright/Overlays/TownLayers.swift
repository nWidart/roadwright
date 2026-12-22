import CoreGraphics
import Foundation

extension TrafficOverlay {
    var outline: CGColor { CGColor(srgbRed: 0.17, green: 0.2, blue: 0.31, alpha: 1) }

    func drawPlots(in ctx: CGContext, zoom: CGFloat) {
        let buildings = geometry.buildings
        let bounds = ctx.boundingBoxOfClipPath.insetBy(dx: -100, dy: -100)
        if filter == nil, let park = geometry.park {
            let r = CGFloat(parkRadius())
            ctx.setFillColor(CGColor(srgbRed: 0.1, green: 0.55, blue: 0.2, alpha: 0.16))
            ctx.setStrokeColor(CGColor(srgbRed: 0.1, green: 0.55, blue: 0.2, alpha: 0.85))
            ctx.setLineWidth(max(1, 1 / zoom))
            for i in groups.indices where buildings[i * 6 + 3] == Float(park) {
                ctx.addEllipse(in: CGRect(origin: buildings.point(i * 6), size: .zero).insetBy(dx: -r, dy: -r))
            }
            ctx.drawPath(using: .fillStroke)
        }
        let bands = layer.scale.bands
        ctx.setStrokeColor(outline)
        ctx.setLineWidth(max(0.8, 0.6 / zoom))
        for i in groups.indices where visible(i) {
            let base = i * 6
            let p = buildings.point(base)
            guard bounds.contains(p) else { continue }
            let w = CGFloat(buildings[base + 4]), h = CGFloat(buildings[base + 5])
            let rect = CGRect(x: -w / 2, y: -h / 2, width: w, height: h)
            ctx.saveGState()
            ctx.translateBy(x: p.x, y: p.y)
            ctx.rotate(by: CGFloat(buildings[base + 2]) - .pi / 2)
            ctx.setFillColor(bands[groups[i]].color)
            ctx.fill(rect)
            ctx.stroke(rect)
            ctx.restoreGState()
        }
    }

    func drawDemand(_ survey: DemandSurvey, in ctx: CGContext, zoom: CGFloat,
                    projection: CGAffineTransform? = nil) {
        // Keep circles and squares upright at every tilt.
        let scale = projection == nil ? zoom : 1
        func place(_ p: CGPoint) -> CGPoint { projection.map { p.applying($0) } ?? p }
        let bands = layer.scale.bands
        let markers: [DemandSurvey.Marker]
        if let selected {
            let route = survey.corridors[selected]
            arc(ctx, place(route.home), place(route.work), color: bands[route.key.band].color,
                width: min(10, 1.5 + 1.4 * log2(CGFloat(route.count + 1))) / scale, zoom: scale)
            markers = Array(route.members.values)
        } else {
            markers = survey.markers
        }
        let bounds = ctx.boundingBoxOfClipPath.insetBy(dx: -12 / scale, dy: -12 / scale)
        ctx.setLineWidth(2 / scale)
        ctx.setStrokeColor(CGColor(gray: 1, alpha: 1))
        for marker in markers {
            let at = place(marker.at)
            guard bounds.contains(at) else { continue }
            let magnitude = log2(CGFloat(marker.count + 1))
            let r = (zoom < 0.5 ? min(7, 3 + 0.6 * magnitude) : min(10, 4 + magnitude)) / scale
            let box = CGRect(origin: at, size: .zero).insetBy(dx: -r, dy: -r)
            ctx.setFillColor(bands[marker.band].color)
            if marker.home { ctx.addEllipse(in: box) } else { ctx.addRect(box) }
            ctx.drawPath(using: .fillStroke)
        }
    }

    func drawFreight(_ freight: FreightLayer, in ctx: CGContext, zoom: CGFloat) {
        let states = freight.states
        let view = ctx.boundingBoxOfClipPath
        func draw(_ i: Int, wide: Bool) {
            let link = freight.links[i], state = states[groups[i]]
            // A curve stays inside the triangle of its three points.
            let reach = max(3, 5 / zoom) * 1.6
            let box = [link.from, link.to, link.control].reduce(CGRect.null) { $0.union(CGRect(origin: $1, size: .zero)) }
            guard view.intersects(box.insetBy(dx: -reach, dy: -reach)) else { return }
            link.draw(in: ctx, colour: layer.scale.bands[groups[i]].color, edge: outline, zoom: zoom,
                      alpha: CGFloat(state.alpha), wide: wide)
        }
        for i in groups.indices where visible(i) && i != selected { draw(i, wide: false) }
        if let selected { draw(selected, wide: true) }
    }

    private func arc(_ ctx: CGContext, _ a: CGPoint, _ b: CGPoint, color: CGColor, width: CGFloat, zoom: CGFloat) {
        let dx = b.x - a.x, dy = b.y - a.y
        let length = hypot(dx, dy)
        guard length > 0 else { return }
        let bend = min(0.14, 40 / length)
        let control = CGPoint(x: (a.x + b.x) / 2 - dy * bend, y: (a.y + b.y) / 2 + dx * bend)
        for border in [true, false] {
            ctx.setStrokeColor(border ? outline : color)
            ctx.setLineWidth(width + (border ? 2 / zoom : 0))
            ctx.move(to: a)
            ctx.addQuadCurve(to: b, control: control)
            ctx.strokePath()
        }
        ctx.setFillColor(color)
        guard length * zoom > 36 else { return }
        let x = (a.x + 2 * control.x + b.x) / 4, y = (a.y + 2 * control.y + b.y) / 4
        let scale = (5 / zoom + width / 3) / length
        let u = dx * scale, v = dy * scale
        ctx.move(to: CGPoint(x: x + u, y: y + v))
        ctx.addLine(to: CGPoint(x: x - u - v, y: y - v + u))
        ctx.addLine(to: CGPoint(x: x - u + v, y: y - v - u))
        ctx.closePath()
        ctx.setStrokeColor(outline)
        ctx.setLineWidth(1.5 / zoom)
        ctx.drawPath(using: .fillStroke)
    }
}

extension FreightLink {
    func sameWay(as other: FreightLink?) -> Bool { from == other?.from && to == other?.to }

    var from: CGPoint { CGPoint(x: CGFloat(fromX), y: CGFloat(fromY)) }
    var control: CGPoint { CGPoint(x: CGFloat(controlX), y: CGFloat(controlY)) }
    var to: CGPoint { CGPoint(x: CGFloat(toX), y: CGFloat(toY)) }
    var middle: CGPoint { CGPoint(x: CGFloat(middleX), y: CGFloat(middleY)) }

    // A dot marks the buyer, and an arrow half way shows how the goods go.
    fileprivate func draw(in ctx: CGContext, colour: CGColor, edge: CGColor, zoom: CGFloat, alpha: CGFloat, wide: Bool) {
        let length = hypot(to.x - from.x, to.y - from.y)
        guard length > 0 else { return }
        let more: CGFloat = wide ? 2 : 1
        let faint = edge.copy(alpha: 0.55 * alpha)!, clear = colour.copy(alpha: 0.92 * alpha)!, full = colour.copy(alpha: alpha)!
        for (colour, width) in [(faint, max(2.2, 4.5 / zoom)), (clear, max(1.3, 2.8 / zoom))] {
            ctx.setStrokeColor(colour)
            ctx.setLineWidth(width * more)
            ctx.move(to: from)
            ctx.addQuadCurve(to: to, control: control)
            ctx.strokePath()
        }
        let r = max(3, 5 / zoom)
        ctx.setFillColor(full)
        ctx.fillEllipse(in: CGRect(origin: to, size: .zero).insetBy(dx: -r, dy: -r))
        let head = r * 1.6 / length
        let u = (to.x - from.x) * head, v = (to.y - from.y) * head
        ctx.move(to: CGPoint(x: middle.x + u, y: middle.y + v))
        ctx.addLine(to: CGPoint(x: middle.x - u - v, y: middle.y - v + u))
        ctx.addLine(to: CGPoint(x: middle.x - u + v, y: middle.y - v - u))
        ctx.closePath()
        ctx.setStrokeColor(faint)
        ctx.setLineWidth(max(0.6, 1.2 / zoom))
        ctx.drawPath(using: .fillStroke)
    }
}
