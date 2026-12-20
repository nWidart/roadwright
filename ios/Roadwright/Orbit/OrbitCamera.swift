import CoreGraphics
import Foundation

struct OrbitCamera: Equatable {
    var camera: Camera
    var angle: Double
    var elevation: Double

    private static func limitedZoom(_ zoom: Double) -> Double {
        min(8, max(0.03, zoom))
    }

    private static func limitedElevation(_ elevation: Double) -> Double {
        min(1.25, max(0.44, elevation))
    }

    init(camera: Camera, angle: Double = .pi / 4, elevation: Double = asin(1 / sqrt(3.0))) {
        self.camera = camera
        self.camera.zoom = Self.limitedZoom(camera.zoom)
        self.angle = angle
        self.elevation = Self.limitedElevation(elevation)
    }

    func project(_ point: CGPoint, height: Double = 0, center: CGPoint) -> CGPoint {
        let x = point.x - camera.x, y = point.y - camera.y
        let u = x * cos(angle) - y * sin(angle)
        let v = x * sin(angle) + y * cos(angle)
        return CGPoint(x: center.x + u * camera.zoom,
                       y: center.y + (v * sin(elevation) - height * cos(elevation)) * camera.zoom)
    }

    func world(_ point: CGPoint, height: Double = 0, center: CGPoint) -> CGPoint {
        let u = (point.x - center.x) / camera.zoom
        let v = ((point.y - center.y) / camera.zoom + height * cos(elevation)) / sin(elevation)
        return CGPoint(x: camera.x + u * cos(angle) + v * sin(angle),
                       y: camera.y - u * sin(angle) + v * cos(angle))
    }

    func magnified(at finger: CGPoint, center: CGPoint) -> Self {
        let anchor = world(finger, center: center)
        var lens = self
        lens.camera = Camera(x: anchor.x, y: anchor.y, zoom: camera.zoom * 1.8)
        return lens
    }

    private mutating func place(_ anchor: CGPoint, at point: CGPoint, center: CGPoint) {
        let ground = world(point, center: center)
        camera.x += anchor.x - ground.x
        camera.y += anchor.y - ground.y
    }

    static func fitting(_ frame: CGRect, in room: CGRect, center: CGPoint,
                        angle: Double, elevation: Double) -> OrbitCamera {
        // The rotated corners span these distances. Leave room above them for roofs.
        let c = abs(cos(angle)), s = abs(sin(angle))
        let width = frame.width * c + frame.height * s
        let depth = frame.width * s + frame.height * c
        var view = OrbitCamera(camera: Camera(x: frame.midX, y: frame.midY, zoom: 1),
                               angle: angle, elevation: elevation)
        let roofs = 32 * cos(view.elevation)
        let height = depth * sin(view.elevation) + roofs
        let zoom = min(room.width / max(1, width), room.height / height)
        view.camera.zoom = limitedZoom(zoom)
        let target = CGPoint(x: room.midX, y: room.midY + roofs * view.camera.zoom / 2)
        view.place(CGPoint(x: frame.midX, y: frame.midY), at: target, center: center)
        return view
    }

    mutating func transform(from: CGPoint, to: CGPoint, center: CGPoint,
                            scale: Double, rotation: Double, tilt: Double) {
        let anchor = world(from, center: center)
        camera.zoom = Self.limitedZoom(camera.zoom * scale)
        angle += rotation
        elevation = Self.limitedElevation(elevation + tilt)
        place(anchor, at: to, center: center)
    }
}

// One gesture lasts for the lifetime of the same, ordered set of fingers.
struct OrbitGesture {
    private enum Mode { case waiting, tilt, move }

    private let camera: OrbitCamera
    private let start: CGPoint
    private let firstY: CGFloat
    private let secondY: CGFloat?
    private let allowsTilt: Bool
    private var mode = Mode.waiting
    private var previous: CGVector?
    private var rotation = 0.0
    private var scale = 1.0

    init(first: CGPoint, second: CGPoint?, camera: OrbitCamera, allowsTilt: Bool = true) {
        self.camera = camera
        self.allowsTilt = allowsTilt
        firstY = first.y
        secondY = second?.y
        if let second {
            start = Self.midpoint(first, second)
            previous = Self.span(first, second)
        } else {
            start = first
        }
    }

    private static func midpoint(_ a: CGPoint, _ b: CGPoint) -> CGPoint {
        CGPoint(x: (a.x + b.x) / 2, y: (a.y + b.y) / 2)
    }

    // A tiny change in position can reverse a short span. Resume measuring
    // pinch and twist only after both fingers are clearly apart again.
    private static func span(_ a: CGPoint, _ b: CGPoint) -> CGVector? {
        let vector = CGVector(dx: b.x - a.x, dy: b.y - a.y)
        return hypot(vector.dx, vector.dy) >= 12 ? vector : nil
    }

    mutating func update(first: CGPoint, second: CGPoint?, center: CGPoint) -> OrbitCamera {
        var view = camera
        guard let second, let secondY else {
            view.transform(from: start, to: first, center: center, scale: 1, rotation: 0, tilt: 0)
            return view
        }

        let mid = Self.midpoint(first, second)
        let dx = mid.x - start.x, dy = mid.y - start.y
        let current = Self.span(first, second)
        if let a = previous, let b = current {
            // The signed angle between successive spans stays small across north.
            rotation += atan2(a.dx * b.dy - a.dy * b.dx, a.dx * b.dx + a.dy * b.dy)
            scale *= hypot(b.dx, b.dy) / hypot(a.dx, a.dy)
        }
        previous = current

        if mode == .waiting {
            // Roundoff in successive deltas can put an exact 4° turn just below the threshold.
            let tolerance = 1e-12
            let pinchOrTurn = abs(scale - 1) >= 0.04 - tolerance || abs(rotation) >= 4 * .pi / 180 - tolerance
            guard pinchOrTurn || hypot(dx, dy) >= 10 else { return camera }
            let together = (first.y - firstY) * (second.y - secondY) > 0
            let vertical = abs(dy) >= 10 && abs(dy) >= 2 * abs(dx)
            mode = allowsTilt && together && vertical && !pinchOrTurn ? .tilt : .move
        }
        if mode == .tilt {
            view.transform(from: start, to: start, center: center, scale: 1, rotation: 0, tilt: dy * 0.005)
        } else {
            view.transform(from: start, to: mid, center: center, scale: scale, rotation: rotation, tilt: 0)
        }
        return view
    }
}

// Integrate a short, linearly decelerating fling from the release time.
struct OrbitGlide {
    let velocity: CGPoint
    let start: TimeInterval
    private let duration = 0.28

    func finished(at now: TimeInterval) -> Bool { now >= start + duration }

    func offset(at now: TimeInterval) -> CGPoint {
        let t = min(duration, max(0, now - start))
        let distance = t * (1 - 0.5 * t / duration)
        return CGPoint(x: velocity.x * distance, y: velocity.y * distance)
    }
}
