import CoreGraphics
import Foundation

func checkOrbitCamera() {
    let center = CGPoint(x: 180, y: 320)
    let camera = Camera(x: 17, y: -42, zoom: 2)
    let iso = OrbitCamera(camera: camera)
    let north = 359 * Double.pi / 180
    let start = CGPoint(x: 110, y: 180)
    let end = CGPoint(x: 220, y: 410)
    let anchor = iso.world(start, center: center)

    func near(_ point: CGPoint, _ expected: CGPoint, line: UInt = #line) {
        precondition(hypot(point.x - expected.x, point.y - expected.y) < 0.000001,
                     "\(point) should be near \(expected)", line: line)
    }

    // Reference points from app/src/map/projection.ts at ground, L1 and L2.
    let point = CGPoint(x: 72, y: -15)
    near(iso.project(point, center: center), CGPoint(x: 219.597979746, y: 386.952719636))
    let low = OrbitCamera(camera: camera, angle: north, elevation: 0.44)
    near(low.project(point, height: 5, center: center), CGPoint(x: 290.925676415, y: 333.132007806))
    let high = OrbitCamera(camera: camera, angle: -2.2, elevation: 1.25)
    near(high.project(point, height: 10, center: center), CGPoint(x: 158.923682908, y: 199.138141556))
    let limited = OrbitCamera(camera: Camera(x: 0, y: 0, zoom: 0), elevation: .pi / 2)
    precondition(limited.camera.zoom == 0.03 && limited.elevation == 1.25)

    for zoom in [0.03, 2, 8] {
        for var view in [iso, low, high] {
            view.camera.zoom = zoom
            for height in [0.0, 5, 10] {
                let screen = view.project(point, height: height, center: center)
                near(view.world(screen, height: height, center: center), point)
            }
        }
    }

    for (scale, tilt, zoom, elevation) in [(0.001, -1.0, 0.03, 0.44), (10.0, 1.0, 8.0, 1.25)] {
        var view = iso
        view.transform(from: start, to: end, center: center, scale: scale, rotation: 0.7, tilt: tilt)
        precondition(view.camera.zoom == zoom && view.elevation == elevation && view.angle == iso.angle + 0.7)
        near(view.project(anchor, center: center), end)
    }

    // Fit a rotated town and its roofs into the space left by a side sheet and toolbar.
    let frame = CGRect(x: -310, y: 35, width: 650, height: 480)
    for room in [CGRect(x: 80, y: 20, width: 240, height: 480), CGRect(x: 10, y: 40, width: 340, height: 95)] {
        let fit = OrbitCamera.fitting(frame, in: room, center: center, angle: -2.2, elevation: 0.44)
        precondition(fit.angle == -2.2 && fit.elevation == 0.44 && fit.camera.zoom > 0.15)
        for x in [frame.minX, frame.maxX] {
            for y in [frame.minY, frame.maxY] {
                for height in [0.0, 30] {
                    let screen = fit.project(CGPoint(x: x, y: y), height: height, center: center)
                    precondition(room.insetBy(dx: -0.001, dy: -0.001).contains(screen))
                }
            }
        }
    }

    // A fling follows the same path on 60 and 120 Hz screens.
    let glide = OrbitGlide(velocity: CGPoint(x: 800, y: -320), start: 5)
    let halfway = glide.offset(at: 5.1)
    let finish = glide.offset(at: 6)
    precondition(halfway.x > 0 && halfway.x < finish.x && halfway.y < 0)
    near(finish, glide.offset(at: 7))
    precondition(glide.finished(at: 6) && !glide.finished(at: 5.1))

    var drag = OrbitGesture(first: start, second: nil, camera: iso)
    let panned = drag.update(first: end, second: nil, center: center)
    near(panned.project(anchor, center: center), end)

    func pair() -> OrbitGesture {
        OrbitGesture(first: CGPoint(x: 60, y: 180), second: CGPoint(x: 160, y: 180), camera: iso)
    }
    // Both fingers move down, but the diagonal is too shallow to tilt.
    var diagonal = pair()
    let pan = diagonal.update(first: CGPoint(x: 66, y: 190), second: CGPoint(x: 166, y: 190), center: center)
    precondition(pan.elevation == iso.elevation)
    near(pan.project(anchor, center: center), CGPoint(x: 116, y: 190))

    // A wide pair can move its midpoint 10 pt with only one finger moving
    // and still stay below both the pinch and twist thresholds.
    var wide = OrbitGesture(first: .zero, second: CGPoint(x: 320, y: 0), camera: iso)
    let one = wide.update(first: .zero, second: CGPoint(x: 320, y: 20), center: center)
    precondition(one.elevation == iso.elevation && one.angle > iso.angle)

    var slide = pair()
    let jitter = slide.update(first: CGPoint(x: 60, y: 171), second: CGPoint(x: 160, y: 171), center: center)
    precondition(jitter == iso)
    let up = slide.update(first: CGPoint(x: 65, y: 170), second: CGPoint(x: 165, y: 170), center: center)
    precondition(up.elevation < iso.elevation)
    near(up.project(anchor, center: center), start)
    // Once tilted, even a wide pinch must leave the starting midpoint fixed.
    let down = slide.update(first: CGPoint(x: 30, y: 220), second: CGPoint(x: 220, y: 240), center: center)
    precondition(down.elevation > iso.elevation && down.angle == iso.angle && down.camera.zoom == 2)
    near(down.project(anchor, center: center), start)

    var pinch = pair()
    let scaled = pinch.update(first: CGPoint(x: 58, y: 180), second: CGPoint(x: 162, y: 180), center: center)
    precondition(scaled.camera.zoom == 2.08)
    let moved = pinch.update(first: CGPoint(x: 60, y: 220), second: CGPoint(x: 160, y: 220), center: center)
    precondition(moved.elevation == iso.elevation)
    near(moved.project(anchor, center: center), CGPoint(x: 110, y: 220))

    var twist = pair()
    for degrees in [1.0, 2, 3, 4] {
        let angle = degrees * .pi / 180
        let dx = 50 * cos(angle), dy = 50 * sin(angle)
        let result = twist.update(first: CGPoint(x: start.x - dx, y: start.y - dy),
                                  second: CGPoint(x: start.x + dx, y: start.y + dy), center: center)
        if degrees < 4 {
            precondition(result == iso)
        } else {
            precondition(abs(result.angle - iso.angle - angle) < 0.000001)
        }
    }

    // Start just west of north and cross both the heading and finger angle seams.
    let turning = OrbitCamera(camera: camera, angle: north)
    let pivot = turning.world(start, center: center)
    for direction in [-1.0, 1.0] {
        var turn = OrbitGesture(first: CGPoint(x: 60, y: 180), second: CGPoint(x: 160, y: 180), camera: turning)
        for step in 1...144 {
            let angle = direction * Double(step) * .pi / 36
            let radius = step == 1 ? 50.0 : 75.0
            let mid = step == 1 ? start : end
            let dx = radius * cos(angle), dy = radius * sin(angle)
            let view = turn.update(first: CGPoint(x: mid.x - dx, y: mid.y - dy),
                                   second: CGPoint(x: mid.x + dx, y: mid.y + dy), center: center)
            precondition(abs(view.angle - north - angle) < 0.000001)
            precondition(abs(view.camera.zoom - radius / 25) < 0.000001)
            near(view.project(pivot, center: center), mid)
        }
    }

    var close = OrbitGesture(first: start, second: start, camera: iso)
    let across = CGPoint(x: 220, y: 180)
    let together = close.update(first: across, second: across, center: center)
    precondition(together.angle == iso.angle && together.camera.zoom == 2)
    near(together.project(anchor, center: center), across)
    let crossed = close.update(first: CGPoint(x: 221, y: 180), second: across, center: center)
    precondition(crossed.angle == iso.angle && crossed.camera.zoom == 2)
    var crossing = pair()
    _ = crossing.update(first: start, second: start, center: center)
    let apart = crossing.update(first: CGPoint(x: 160, y: 180), second: CGPoint(x: 60, y: 180), center: center)
    precondition(apart == iso)
    let resumed = crossing.update(first: CGPoint(x: 190, y: 180), second: CGPoint(x: 30, y: 180), center: center)
    precondition(resumed.angle == iso.angle && resumed.camera.zoom == 3.2)
}
