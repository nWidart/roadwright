import UIKit

extension InspectionDetail {
    func draw(in ctx: CGContext, status: Status, zoom: CGFloat, blend: CGFloat) {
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

        if let building {
            let other = building.residents ? work : home
            var places: [CGPoint] = []
            for person in building.people {
                guard let point = person.other, !places.contains(point) else { continue }
                places.append(point)
                let line = CGMutablePath()
                line.move(to: building.at)
                line.addLine(to: point)
                stroke(line, ink, max(1.4, 4 * pixel))
                stroke(line, other, max(0.6, 2 * pixel))
            }
            for point in places { ring(point, other) }
            ring(building.at, building.residents ? home : work)
            return
        }

        if frame.usual.count >= 4 {
            let path = frame.usual.path(0, frame.usual.count / 2)
            stroke(path, ink, max(2.4, 8 * pixel))
            ctx.setLineDash(phase: 0, lengths: [max(3, 10 * pixel), max(2.2, 7 * pixel)])
            stroke(path, .white, max(1.2, 4 * pixel))
            ctx.setLineDash(phase: 0, lengths: [])
        }
        if frame.route.count >= 4 {
            let path = frame.route.path(0, frame.route.count / 2)
            stroke(path, ink, max(2.2, 7 * pixel))
            stroke(path, paint(0xffd43b), max(1.2, 4 * pixel))
        }
        let marks = frame.marks
        for i in stride(from: 0, to: marks.count, by: 3) where marks[i + 2] != 0 {
            let kind = marks[i + 2]
            ring(marks.point(i), kind == 1 ? home : kind == 2 ? work : destination)
        }
        if let point = position(in: status, blend: blend) { ring(point, .white, here: true) }
    }
}
