import Foundation

func checkOrbitMesh(_ map: TownMap) {
    var orbit = map.orbit!
    let river = OrbitMesh(map)
    checkTriangles(river)
    precondition(river.vertices.contains { $0.color == SIMD4<Float>(0x74, 0xc7, 0xec, 255) / 255 })
    precondition(river.vertices.contains { $0.position.z > 3 })

    // Cross under a ramp. Its middle sample is a quarter level up,
    // independent of the distance between its endpoints.
    var town = map
    town.terrain = []
    town.trees = []
    town.buildings = []
    town.laneWidth = 3.5
    town.surfaces = [2, 8, 8, 8, 500, 0, 600, 0] // Only used in 2D.
    orbit.levelHeight = 7
    orbit.pavement = [
        2, 8, 8, 8, 32, -40, 32, 40,
        2, 8, 3.5, 8, 0, -60, 60, -60,
        2, 33.33, 14, 33.33, 0, -60, 60, -60,
    ]
    orbit.junctions = [3, 4, 8, 32, 44, 28, 40, 36, 40, 32, 48]
    orbit.markings = [2, 3, 8, 32, -40, 32, 40, 2, 0, 33.33, 0, -60, 60, -60]
    orbit.bridges = [2, 8, 8, 32, 10, 32, 30]
    orbit.raised = [
        4, 0, 8, 8, 14, 0, 0, 0, 14, 0, 0.25, 14, 0, 0.25, 68, 0, 1,
        2, 4, 8, 8, 8, 14, 0, 0.25, 68, 0, 1,
        2, 0, 8, 14, 14, 76, 0, 1, 132, 0, 2,
    ]
    orbit.raisedJunctions = [4, 1, 4, 14, 72, 0, 68, -4, 76, -4, 76, 4, 68, 4]
    town.orbit = orbit
    let mesh = OrbitMesh(town)
    checkTriangles(mesh)
    let crossing = heights(mesh, 33, 1)
    precondition(crossing.contains { abs($0) < 0.01 })
    precondition(abs(crossing.max()! - (1.75 + 19 * 5.25 / 54)) < 0.01)
    precondition(abs(heights(mesh, 7, 1).max()! - 0.875) < 0.01)
    precondition(abs(heights(mesh, 72, 1).max()! - 7) < 0.05)
    precondition(abs(heights(mesh, 104, 1).max()! - 10.5) < 0.01)
    precondition(heights(mesh, 32, 0).max()! > 3.5) // Paint follows the slope.
    precondition(heights(mesh, 32, -20).max()! > 0) // Ground paint.
    precondition(heights(mesh, 37, 20).max()! > (heights(mesh, 37, -20).max() ?? -1)) // Bridge edge.
    precondition(heights(mesh, 29, 44).max()! >= 0) // Outside the triangle, inside the round patch.
    // Narrow slip lanes tuck under the main road. Check the paint gap too.
    let layers = heights(mesh, 5, -60).filter { $0 > -0.03 }
    precondition(layers.count == 2 && abs(layers[0] - layers[1]) > 0.01)
    precondition(heights(mesh, 3, -60).max()! > layers.max()!)
    precondition((heights(mesh, 550, 0).max() ?? -1) < 0)

    // Facing zero puts the long frontage along y. Clear trees from
    // both the lot and the road, but keep the one in open country.
    town.buildings = [100, 100, 0, 0, 40, 20]
    town.trees = [100, 100, 4, 32, -20, 4, 200, 200, 4]
    let planted = OrbitMesh(town)
    town.trees = [200, 200, 4]
    precondition(planted.indices.count == OrbitMesh(town).indices.count)
    precondition(heights(planted, 100, 112).max()! > 3)
    precondition((heights(planted, 112, 100).max() ?? -1) < 0)
    precondition(heights(planted, 201, 200).max()! > 3)
}

private func checkTriangles(_ mesh: OrbitMesh) {
    precondition(!mesh.indices.isEmpty && mesh.indices.count.isMultiple(of: 3))
    precondition(mesh.indices.allSatisfy { Int($0) < mesh.vertices.count })
    for vertex in mesh.vertices {
        let p = vertex.position, c = vertex.color
        precondition(p.x.isFinite && p.y.isFinite && p.z.isFinite)
        precondition((0...1).contains(c.x) && (0...1).contains(c.y) && (0...1).contains(c.z) && c.w == 1)
    }
}

// Intersect the actual indexed triangles with a vertical line.
private func heights(_ mesh: OrbitMesh, _ x: Float, _ y: Float) -> [Float] {
    func point(_ i: Int) -> SIMD3<Float> { mesh.vertices[Int(mesh.indices[i])].position }
    var hits = [Float]()
    for i in stride(from: 0, to: mesh.indices.count, by: 3) {
        let a = point(i), b = point(i + 1) - a, c = point(i + 2) - a
        let det = b.x * c.y - b.y * c.x
        if det == 0 { continue }
        let u = ((x - a.x) * c.y - (y - a.y) * c.x) / det
        let v = ((y - a.y) * b.x - (x - a.x) * b.y) / det
        if u >= 0 && v >= 0 && u + v <= 1 { hits.append(a.z + b.z * u + c.z * v) }
    }
    return hits
}
