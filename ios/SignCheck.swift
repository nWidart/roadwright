import CoreGraphics

func checkSigns() {
    func near(_ a: CGPoint, _ x: CGFloat, _ y: CGFloat) -> Bool { hypot(a.x - x, a.y - y) < 0.001 }
    // Traffic goes down the map past this sign, so its point is at the bottom.
    let down = JunctionControl([4, 10, 20, .pi / 2, 0, 0], at: 0)
    let triangle = JunctionControl.corners(down.kind, facing: down.facing)
    precondition(triangle.count == 3 && near(triangle[0], 0, 1))
    // Traffic to the right: the point of the triangle and of the diamond too.
    precondition(near(JunctionControl.corners(4, facing: 0)[0], 1, 0))
    let diamond = JunctionControl.corners(6, facing: .pi / 4)
    precondition(diamond.count == 4 && near(diamond[0], 0.7071, 0.7071))
    // A stop sign has a flat side ahead, half way between two corners.
    let stop = JunctionControl.corners(5, facing: 0)
    precondition(stop.count == 8 && near(stop[0], 0.9239, 0.3827) && near(stop[7], 0.9239, -0.3827))
}
