import Foundation

func checkOrbitRoadOverlay() {
    let center = CGPoint(x: 147, y: 212)
    let camera = OrbitCamera(camera: Camera(x: 6, y: 10, zoom: 2.5), angle: -1.2, elevation: 0.44)
    let view = OrbitRoadProjection(camera: camera, center: center, levelHeight: 6)
    func near(_ point: CGPoint, _ x: Double, _ y: Double, _ height: Double, line: UInt = #line) {
        let expected = camera.project(CGPoint(x: x, y: y), height: height, center: center)
        precondition(hypot(point.x - expected.x, point.y - expected.y) < 0.001,
                     "\(point) should be near \(expected)", line: line)
    }

    // The line runs with traffic. A flipped ramp starts under the finger.
    let curve: [Float] = [80, 60, 80, 0, 0, 0]
    let flipped = view.roads(line: curve, paths: [], from: 1, to: 2, flipped: true, paired: false)
    let lane = flipped[0]
    near(lane.points[0], 80, 60, 12)
    near(lane.points[1], 80, 0, 6 + 6 * 80 / 140)
    near(lane.points[2], 0, 0, 6)
    // Project the road width in metres, including the shared corner at a bend.
    let rim = view.outline(lane, width: 8)
    precondition(rim.count == 6)
    near(rim[0], 84, 60, 12)
    near(rim[1], 84, -4, 6 + 6 * 80 / 140)
    near(rim.last!, 76, 60, 12)
    // At town scale a thin curve must stay hollow on the inside.
    let narrow = view.surface(lane, width: 0.5)
    precondition(narrow.contains(lane.points[1]))
    let inside = CGPoint(x: lane.points.map(\.x).reduce(0, +) / 3,
                         y: lane.points.map(\.y).reduce(0, +) / 3)
    precondition(!narrow.contains(inside))

    // Rust may keep the first part flat. Use the supplied samples in
    // traffic order even when the start is the last sample.
    let flat = view.roads(line: curve, paths: [], from: 1, to: 2, flipped: true, paired: false,
                          heights: [2, 1, 1])
    near(flat[0].points[1], 80, 0, 6)
    let pass = view.crossings([80, 15, 5], roads: flat)
    near(CGPoint(x: Double(pass[0]), y: Double(pass[1])), 80, 15, 7.5)
    precondition(view.slipLevel(end: 0, flipped: true, from: 1, to: 2) == 2)
    precondition(view.slipLevel(end: 1, flipped: true, from: 1, to: 2) == 1)
    precondition(view.slipLevel(end: 1, flipped: false, from: 1, to: 2) == 2)

    // The median joins the pins only. Each carriageway has its own direction.
    let pair = view.roads(line: [0, 0, 120, 0], paths: [[0, 8, 120, 8], [120, -8, 0, -8]],
                          from: 0, to: 2, flipped: false, paired: true)
    precondition(pair.count == 2)
    near(pair[0].points.first!, 0, 8, 0)
    near(pair[0].points.last!, 120, 8, 12)
    near(pair[1].points.first!, 120, -8, 12)
    near(pair[1].points.last!, 0, -8, 0)

    // Discard endpoint marks. Crossings, problems and passes sit on the
    // nearest part of the preview, even between samples on a slope.
    let marks = view.crossings([0, 0, 1, 120, 0, 2, 30, -8, 5, 90, 8, 4, 60, 8, 3], roads: pair)
    precondition(marks.count == 9 && marks[2] == 5 && marks[5] == 4 && marks[8] == 3)
    near(CGPoint(x: Double(marks[0]), y: Double(marks[1])), 30, -8, 3)
    near(CGPoint(x: Double(marks[3]), y: Double(marks[4])), 90, 8, 9)
    near(CGPoint(x: Double(marks[6]), y: Double(marks[7])), 60, 8, 6)
    near(view.point(.zero, level: 2), 0, 0, 12)
    let guides = view.guides([0, 0, 120, 0, 120, 22, 120, 0], start: .zero, from: 1, to: 2, runOn: 0)
    near(guides[0], 0, 0, 6)
    near(guides[1], 120, 0, 12)
    near(guides[2], 120, 22, 12)
    near(guides[3], 120, 0, 12)
    // A guide behind the deck must still be visible beyond the pin.
    let extended = view.guides([0, 0, 120, 0], start: .zero, from: 1, to: 2)
    precondition(abs(hypot(extended[1].x - guides[1].x, extended[1].y - guides[1].y) - 32) < 0.001)
    precondition(view.guides([0, 0, 0, 0], start: nil, from: 1, to: 1, runOn: 32).isEmpty)

    // A short turn consists of several native pieces. A repeated point
    // must not produce an invalid normal or a line across the bend.
    let turn = view.roads(line: [0, 0, 40, 30], paths: [[0, 0, 0, 0, 40, 0], [40, 0, 40, 30]],
                          from: 0, to: 0, flipped: false, paired: false)
    precondition(turn.count == 2 && turn[0].points.count == 2)
    near(turn[0].points.last!, 40, 0, 0)
    near(turn[1].points.first!, 40, 0, 0)
    let pieces = view.roads(line: [0, 0, 100, 0], paths: [[0, 0, 40, 0], [40, 0, 100, 0]],
                            from: 0, to: 2, flipped: false, paired: false, heights: [0, 0, 0, 2])
    near(pieces[0].points.last!, 40, 0, 0)
    near(pieces[1].points.last!, 100, 0, 12)
    precondition(view.roads(line: [0, 0, 0, 0], paths: [], from: 0, to: 0, flipped: false, paired: false).isEmpty)
}
