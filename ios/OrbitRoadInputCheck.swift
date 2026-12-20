import Foundation

func checkOrbitRoadInput(_ map: TownMap) {
    let paths = MapPaths(map)
    let center = CGPoint(x: 196, y: 426)
    let low = OrbitCamera(camera: Camera(x: 250, y: 400, zoom: 1), angle: 0, elevation: 0.44)
    let input = OrbitRoadInput(camera: low, center: center, map: paths, options: RoadOptions(), paired: false)
    func screen(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
        CGPoint(x: center.x + x, y: center.y + y)
    }
    func check(_ point: CGPoint, _ expected: CGPoint, line: UInt = #line) {
        precondition(hypot(point.x - expected.x, point.y - expected.y) < 0.000001,
                     "\(point) should be near \(expected)", line: line)
    }

    // Measure travel in points, even along the foreshortened axis.
    let pin = CGPoint(x: 250, y: 400)
    var stroke = input.begin(center)
    input.move(&stroke, to: screen(0, 6))
    precondition(!stroke.dragged && stroke.near(pin))
    input.move(&stroke, to: screen(0, 13))
    precondition(stroke.dragged && stroke.near(pin) && !stroke.drawsFromOrigin)
    input.move(&stroke, to: screen(0, 22))
    precondition(!stroke.near(pin) && !stroke.drawsFromOrigin)
    input.move(&stroke, to: screen(0, 23))
    precondition(stroke.drawsFromOrigin)
    input.move(&stroke, to: center)
    precondition(stroke.drawsFromOrigin && stroke.near(pin))
    var hold = input.begin(center)
    hold.placingPin = true
    input.move(&hold, to: screen(0, 50))
    precondition(hold.dragged && !hold.drawsFromOrigin)

    // A bend must be visible on screen. Its control point stays in metres.
    for bow in [10.0, 20.0] {
        var drag = input.begin(center)
        input.move(&drag, to: low.project(CGPoint(x: 300, y: 400 + bow), center: center))
        input.move(&drag, to: screen(100, 0))
        precondition(drag.shape(from: pin) == (bow == 10 ? .follow : .bend(x: 300, y: 440)))
        precondition(drag.shape(from: pin, holdRadius: true) == .follow)
    }
    var rotated = low
    rotated.angle = 4.7
    let across = OrbitRoadInput(camera: rotated, center: center, map: paths, options: RoadOptions(), paired: false)
    for offset in [5.0, 5.1] {
        var drag = across.begin(center)
        across.move(&drag, to: screen(50, offset))
        across.move(&drag, to: screen(100, 0))
        precondition((drag.shape(from: pin) == .follow) == (offset == 5))
    }

    // A lift at the last preview position must not thin the trace again.
    var full = input.begin(center)
    for i in 1...128 {
        input.move(&full, to: screen(CGFloat(i) * 8, i == 64 ? 12 : 0))
    }
    let preview = full.shape(from: pin)
    precondition(preview != .follow)
    input.move(&full, to: screen(1024, 0))
    precondition(full.shape(from: pin) == preview)

    // After turning, measure from the visible L1 pin, but aim on L2.
    let height = Double(map.orbit!.levelHeight)
    let turned = OrbitCamera(camera: Camera(x: 172, y: 390, zoom: 6), angle: 1.7, elevation: 0.44)
    let ramp = OrbitRoadInput(camera: turned, center: center, map: paths,
                              options: RoadOptions(startLevel: 1, level: 2), paired: false)
    let top = CGPoint(x: 350, y: 400)
    let start = turned.project(pin, height: height, center: center)
    let finish = turned.project(top, height: 2 * height, center: center)
    var climb = ramp.begin(start)
    precondition(climb.near(pin))
    ramp.move(&climb, to: CGPoint(x: (start.x + finish.x) / 2, y: (start.y + finish.y) / 2))
    ramp.move(&climb, to: finish)
    check(climb.point, top)
    precondition(climb.shape(from: pin) == .follow)
    let corner = CGPoint(x: start.x, y: start.y + 23)
    var bend = ramp.begin(corner)
    ramp.move(&bend, to: finish)
    let control = turned.world(corner, height: 2 * height, center: center)
    precondition(bend.shape(from: pin) == .bend(x: Float(control.x), y: Float(control.y)))

    // River crossing. The left end is 30 m away but only 13 pt away.
    let left = CGPoint(x: 130, y: 270)
    let right = CGPoint(x: 370, y: 270)
    let down = low.project(CGPoint(x: 130, y: 240), center: center)
    let up = low.project(right, center: center)
    var slide = input.begin(up)
    input.move(&slide, to: CGPoint(x: up.x + 15, y: up.y))
    check(slide.point, right)
    precondition(slide.dragged && !slide.near(right))
    var bridge = input.begin(down)
    check(bridge.origin, left)
    input.move(&bridge, to: CGPoint(x: down.x + 5, y: down.y))
    precondition(!bridge.dragged)
    input.move(&bridge, to: CGPoint(x: (down.x + up.x) / 2, y: (down.y + up.y) / 2))
    input.move(&bridge, to: up)
    check(bridge.point, right)
    precondition(bridge.shape(from: bridge.origin) == .follow && bridge.reach == 16)
    input.move(&bridge, to: up)
    check(bridge.point, right)
    precondition(bridge.shape(from: bridge.origin) == .follow)

    // Keep the 36 m cap and the 16 pt circle. A touch on the street
    // itself must not jump to its open end beyond Rust's normal reach.
    for point in [CGPoint(x: 130, y: 233), CGPoint(x: 147, y: 270), CGPoint(x: 130, y: 300)] {
        check(input.begin(low.project(point, center: center)).point, point)
    }
    for (options, paired) in [(RoadOptions(assisted: false), false), (RoadOptions(), true)] {
        let precise = OrbitRoadInput(camera: low, center: center, map: paths, options: options, paired: paired)
        check(precise.begin(down).point, CGPoint(x: 130, y: 240))
    }

    // The L1 ramp end is closer in pixels than the nearer L1 street.
    // Ignore the ground end exactly under the finger.
    var stacked = map
    stacked.roads = [2, 8, 7, 250, 425, 250, 520, 2, 8, 7, 263, 400, 350, 400,
                     2, 8, 7, 250, 400, 180, 400]
    stacked.levels = Data([1, 2, 1, 1, 0, 0])
    stacked.oneWay = [false, false, false]
    let elevated = OrbitRoadInput(camera: low, center: center, map: MapPaths(stacked),
                                  options: RoadOptions(startLevel: 1, level: 1), paired: false)
    let aim = low.project(pin, height: height, center: center)
    check(elevated.begin(aim).point, CGPoint(x: 250, y: 425))
    var approach = elevated.begin(screen(-80, -40))
    elevated.move(&approach, to: aim)
    check(approach.point, CGPoint(x: 250, y: 425))
}
