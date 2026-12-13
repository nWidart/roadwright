import CoreGraphics

extension Camera {
    func world(_ point: CGPoint, center: CGPoint) -> CGPoint {
        CGPoint(x: x + (point.x - center.x) / zoom, y: y + (point.y - center.y) / zoom)
    }

    func zoomed(by scale: CGFloat, at point: CGPoint, center: CGPoint) -> Camera {
        let anchor = world(point, center: center)
        let next = min(8, max(0.03, zoom * scale))
        return Camera(
            x: anchor.x - (point.x - center.x) / next,
            y: anchor.y - (point.y - center.y) / next, zoom: next)
    }
}

// Decode the Rust snapshot once per map change. Moving vehicles arrive separately.
struct MapPaths {
    let snapshot: TownMap
    var terrain: [(kind: Int, width: CGFloat, path: CGPath)] = []
    var roads: [(speed: Float, width: CGFloat, path: CGPath)] = []

    init(_ map: TownMap) {
        self.snapshot = map
        let land = map.terrain
        var i = 0
        while i < land.count {
            let count = Int(land[i + 2])
            terrain.append((Int(land[i]), CGFloat(land[i + 1]), land.path(i + 3, count)))
            i += 3 + count * 2
        }
        // Fertile soil can overlap a river. Draw the water over it.
        terrain.sort { ($0.kind == 3 ? -1 : $0.kind) < ($1.kind == 3 ? -1 : $1.kind) }
        let streets = map.roads
        i = 0
        while i < streets.count {
            let count = Int(streets[i])
            roads.append((streets[i + 1], CGFloat(streets[i + 2]), streets.path(i + 3, count)))
            i += 3 + count * 2
        }
    }
}

extension Array where Element == Float {
    func point(_ i: Int) -> CGPoint { CGPoint(x: CGFloat(self[i]), y: CGFloat(self[i + 1])) }
    func path(_ offset: Int, _ count: Int) -> CGPath {
        let path = CGMutablePath()
        for i in 0..<count {
            let p = point(offset + i * 2)
            if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
        }
        return path
    }
}

// Keep the loupe clear of the finger near the top and side edges.
struct Magnifier {
    let center: CGPoint
    let frame: CGRect

    init(finger: CGPoint, bounds: CGRect) {
        let radius: CGFloat = 48
        let margin = radius + 8
        let x = min(bounds.maxX - margin, max(margin, finger.x))
        let y = finger.y < margin + 90 ? finger.y + 90 : finger.y - 90
        center = CGPoint(x: x, y: y)
        frame = CGRect(x: x - radius, y: y - radius, width: radius * 2, height: radius * 2)
    }
}
