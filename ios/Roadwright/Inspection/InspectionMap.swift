import UIKit

extension InspectionDetail {
    // The ends of the freight route, for VoiceOver.
    var marks: [MapMark] {
        guard frame.noiseRoute.count >= 4 else { return [] }
        return [MapMark(label: "Start of the observed freight route", at: frame.noiseRoute.point(0)),
                MapMark(label: "End of the observed freight route", at: frame.noiseRoute.point(frame.noiseRoute.count - 2))]
    }

    func draw(in ctx: CGContext, status: Status, zoom: CGFloat, blend: CGFloat,
              view: OrbitInspection? = nil) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        let pixel = 1 / zoom
        let ink = paint(0x2b3350)
        let home = paint(0x7dffb0), work = paint(0x7db8ff), destination = paint(0xffc857)

        func stroke(_ path: CGPath, _ color: UIColor, _ width: CGFloat) {
            ctx.addPath(path)
            ctx.setStrokeColor(color.cgColor)
            ctx.setLineWidth(width)
            ctx.strokePath()
        }
        func ring(_ point: CGPoint, _ color: UIColor, here: Bool = false) {
            let r = max(here ? 5 : 8.5, 9 * pixel)
            let path = CGPath(ellipseIn: CGRect(x: point.x - r, y: point.y - r, width: 2 * r, height: 2 * r),
                              transform: nil)
            stroke(path, ink, max(1.4, 6 * pixel))
            stroke(path, color, max(0.7, 3 * pixel))
        }

        func place(_ point: CGPoint) -> CGPoint { view?.roof(point) ?? point }

        func path(_ flat: CGPath, _ line: [Float], levels: [Float]) -> CGPath {
            guard let view else { return flat }
            let result = CGMutablePath()
            if let road = view.projection.road(line, from: 0, to: 0, heights: levels) {
                result.addLines(between: road.points)
            }
            return result
        }

        if let building {
            let other = building.residents ? work : home
            for point in places {
                let line = CGMutablePath()
                line.move(to: place(building.at))
                line.addLine(to: place(point))
                stroke(line, ink, max(1.4, 4 * pixel))
                stroke(line, other, max(0.6, 2 * pixel))
            }
            for point in places { ring(place(point), other) }
            ring(place(building.at), building.residents ? home : work)
            return
        }

        let freight = frame.noiseRoute
        if freight.count >= 4 || frame.usual.count >= 4 {
            let path = freight.isEmpty ? path(dashes, frame.usual, levels: frame.usualLevels) : path(dashes, freight, levels: [])
            stroke(path, ink, max(2.4, 8 * pixel))
            ctx.setLineDash(phase: 0, lengths: [max(3, 10 * pixel), max(2.2, 7 * pixel)])
            stroke(path, .white, max(1.2, 4 * pixel))
            ctx.setLineDash(phase: 0, lengths: [])
        }
        if frame.route.count >= 4 {
            let path = path(route, frame.route, levels: frame.routeLevels)
            stroke(path, ink, max(2.2, 7 * pixel))
            stroke(path, paint(0xffd43b), max(1.2, 4 * pixel))
        }
        if freight.count >= 4 {
            ring(place(freight.point(0)), work)
            ring(place(freight.point(freight.count - 2)), destination)
        }
        let marks = frame.marks
        for i in stride(from: 0, to: marks.count, by: 3) where marks[i + 2] != 0 {
            let kind = marks[i + 2]
            ring(place(marks.point(i)), kind == 1 ? home : kind == 2 ? work : destination)
        }
        let here = view?.position(self, status: status, blend: blend) ?? position(in: status, blend: blend)
        if let here { ring(here, .white, here: true) }
    }
}
