import CoreGraphics
import Foundation

// The line of a planned road, with a height in levels at each point. The
// rules are those of the web's map/decks.ts and map/strips.ts.
struct PlanLine {
    struct Point {
        var x, y, h: CGFloat
        var place: CGPoint { CGPoint(x: x, y: y) }
    }

    // How far a shadow falls to the south east for each level, m.
    static let fall: CGFloat = 2.6
    // Lower than this, a road is drawn on the ground.
    static let raisedFrom: CGFloat = 0.02
    static let highest = 2
    private static let step: CGFloat = 0.1

    var points: [Point]

    init(_ points: [Point]) { self.points = points }

    init(_ line: [Float], heights: [Float], shift: CGFloat = 0) {
        points = []
        for i in stride(from: 0, to: line.count - 1, by: 2) {
            let p = line.point(i)
            // Two points in one place have no direction.
            if let last = points.last, hypot(p.x - last.x, p.y - last.y) < 0.001 { continue }
            points.append(Point(x: p.x, y: p.y, h: i / 2 < heights.count ? CGFloat(heights[i / 2]) : 0))
        }
        if shift != 0 { points = moved(shift) }
    }

    init(_ line: PlanLine, offset: CGFloat) {
        points = offset == 0 ? line.points : line.moved(offset)
    }

    func lifted(by lift: CGVector) -> PlanLine {
        PlanLine(points.map { Point(x: $0.x + lift.dx * $0.h, y: $0.y + lift.dy * $0.h, h: $0.h) })
    }

    static func level(of height: CGFloat) -> Int {
        height < raisedFrom ? 0 : min(highest, max(1, Int(height.rounded())))
    }

    var levels: ClosedRange<Int> {
        let heights = points.map(\.h)
        return Self.level(of: heights.min() ?? 0)...Self.level(of: heights.max() ?? 0)
    }

    // The line this far to the right, with its corners on the bisectors.
    private func moved(_ distance: CGFloat) -> [Point] {
        var before = CGPoint.zero
        return points.indices.map { i in
            let p = points[i]
            var next = CGPoint.zero
            if i + 1 < points.count {
                let q = points[i + 1], length = hypot(q.x - p.x, q.y - p.y)
                next = CGPoint(x: (p.y - q.y) / length, y: (q.x - p.x) / length)
            }
            let ends = i == 0 || i + 1 == points.count
            let scale = ends ? distance : distance / max(0.5, 1 + before.x * next.x + before.y * next.y)
            defer { before = next }
            return Point(x: p.x + (before.x + next.x) * scale, y: p.y + (before.y + next.y) * scale, h: p.h)
        }
    }

    func path(offset: CGFloat = 0) -> CGPath {
        Self.path(offset == 0 ? points : moved(offset))
    }

    private static func path(_ points: [Point]) -> CGPath {
        let path = CGMutablePath()
        path.addLines(between: points.map(\.place))
        return path
    }

    var shadow: CGPath {
        let path = CGMutablePath()
        path.addLines(between: points.map { CGPoint(x: $0.x + $0.h * Self.fall, y: $0.y + $0.h * Self.fall) })
        return path
    }

    // The parts drawn at one level. Where the line goes from one level to
    // the next, both parts run to the place between them.
    func stretches(at level: Int) -> [PlanLine] {
        var found = [[Point]]()
        var open = false
        for (a, b) in zip(points, points.dropFirst()) {
            let start = Self.level(of: a.h), end = Self.level(of: b.h)
            guard level >= min(start, end), level <= max(start, end) else { continue }
            func cut(_ side: Int) -> Point {
                let lower = side < level ? level - 1 : level
                let h = lower == 0 ? Self.raisedFrom : CGFloat(lower) + 0.5
                return Self.between(a, b, (h - a.h) / (b.h - a.h))
            }
            if !open {
                found.append([start == level ? a : cut(start)])
                open = true
            }
            found[found.count - 1].append(end == level ? b : cut(end))
            open = end == level
        }
        return found.map(PlanLine.init)
    }

    // The parts of one shade, each with the height it is drawn at. A
    // straight ramp has a point only at each end, so put in more.
    var runs: [(path: CGPath, height: CGFloat)] {
        guard var last = points.first else { return [] }
        func shade(_ p: Point) -> CGFloat { (p.h / Self.step).rounded() * Self.step }
        var found = [(points: [last], height: shade(last))]
        for p in points.dropFirst() {
            let count = max(1, Int((abs(p.h - last.h) / Self.step).rounded(.up)))
            for i in 1...count {
                let q = Self.between(last, p, CGFloat(i) / CGFloat(count))
                found[found.count - 1].points.append(q)
                if shade(q) != found[found.count - 1].height { found.append(([q], shade(q))) }
            }
            last = p
        }
        found.removeAll { $0.points.count < 2 }
        // Two square ends that only touch show a hairline of what is below.
        for i in found.indices.dropFirst() {
            let a = found[i].points[0], b = found[i].points[1]
            let length = max(0.001, hypot(b.x - a.x, b.y - a.y))
            found[i].points[0] = Self.between(a, b, -0.3 / length)
        }
        return found.map { (Self.path($0.points), $0.height) }
    }

    // Every so many metres along the line, with the direction there.
    func walk(from first: CGFloat, every: CGFloat, _ visit: (_ at: Point, _ along: CGVector) -> Void) {
        var next = first, done: CGFloat = 0
        for (a, b) in zip(points, points.dropFirst()) {
            let length = hypot(b.x - a.x, b.y - a.y)
            guard length > 0 else { continue }
            while next <= done + length {
                visit(Self.between(a, b, (next - done) / length),
                      CGVector(dx: (b.x - a.x) / length, dy: (b.y - a.y) / length))
                next += every
            }
            done += length
        }
    }

    private static func between(_ a: Point, _ b: Point, _ t: CGFloat) -> Point {
        Point(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, h: a.h + (b.h - a.h) * t)
    }
}
