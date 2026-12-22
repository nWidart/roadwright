import CoreGraphics
import Foundation

// A small picture of part of the map, a few pixels for each metre.
private struct Canvas {
    let ctx: CGContext
    let area: CGRect
    let scale: CGFloat

    init(_ area: CGRect, scale: CGFloat) {
        self.area = area
        self.scale = scale
        ctx = CGContext(data: nil, width: Int(area.width * scale), height: Int(area.height * scale), bitsPerComponent: 8,
            bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        ctx.translateBy(x: 0, y: area.height * scale)
        ctx.scaleBy(x: scale, y: -scale)
        ctx.translateBy(x: -area.minX, y: -area.minY)
    }

    subscript(x: CGFloat, y: CGFloat) -> [Int] {
        let at = Int((y - area.minY) * scale) * ctx.bytesPerRow + Int((x - area.minX) * scale) * 4
        return (0..<4).map { Int(ctx.data!.load(fromByteOffset: at + $0, as: UInt8.self)) }
    }
}

private func near(_ pixel: [Int], _ colour: CGColor, by: Int = 14) -> Bool {
    zip(pixel, colour.components!).allSatisfy { abs($0 - Int(($1 * 255).rounded())) <= by }
}

@MainActor
func checkFlatMap(_ game: Game) throws {
    let art = try FlatArt(folder: URL(fileURLWithPath: "target/mobile/MapArt"))
    checkGrid()
    checkSheets()
    let map = MapPaths(game)
    guard let reading = FlatReading(map, after: nil) else { fatalError("The town did not move on") }
    precondition(FlatReading(MapPaths(map.snapshot), after: nil) == nil, "A picture without a game has no scenery")
    let scene = FlatScene(map, reading, art: art)
    checkGround(map, scene, art)
    checkQueues(map, reading, art)
    checkEdit(game, map, reading, art)
    checkVehicles(game.advance(steps: 0), map, reading, art)
    checkParking(map, reading, art)
}

private func checkGrid() {
    let grid = FlatGrid(zoom: 2, scale: 4, side: 512)
    precondition(grid.area(FlatGrid.Tile(x: -1, y: 2)) == CGRect(x: -128, y: 256, width: 128, height: 128))
    let view = CGRect(x: -10, y: 0, width: 148, height: 128)
    let tiles = grid.tiles(covering: view)
    precondition(Set(tiles) == Set((-1...1).map { FlatGrid.Tile(x: $0, y: 0) }))
    precondition(tiles.first == FlatGrid.Tile(x: 0, y: 0), "The middle comes first")
    precondition(grid.tiles(covering: view, margin: 1).count == 15)
    precondition(grid.tiles(covering: .null).isEmpty)
    precondition(grid.serves(FlatGrid(zoom: 3, scale: 6)) && !grid.serves(FlatGrid(zoom: 4, scale: 8)))
}

private func checkGround(_ map: MapPaths, _ scene: FlatScene, _ art: FlatArt) {
    let row = map.snapshot.surfaces
    let a = row.point(4), b = row.point(6), width = CGFloat(row[2])
    let length = hypot(b.x - a.x, b.y - a.y)
    let along = CGVector(dx: (b.x - a.x) / length, dy: (b.y - a.y) / length)
    // A quarter of the way along, and beside the paint in the middle.
    func beside(_ metres: CGFloat) -> CGPoint {
        CGPoint(x: a.x + (b.x - a.x) / 4 - along.dy * metres, y: a.y + (b.y - a.y) / 4 + along.dx * metres)
    }
    let area = CGRect(origin: beside(0), size: .zero).insetBy(dx: -20, dy: -20)
    let canvas = Canvas(area, scale: 8)
    FlatPainter(canvas.ctx, zoom: 4, scale: 8, art: art).paint(scene, in: area)
    let lane = beside(width / 4), kerb = beside(width / 2 + art.kerb / 2)
    precondition(near(canvas[lane.x, lane.y], art.surface(row[1]).colour))
    precondition(near(canvas[kerb.x, kerb.y], art.ink))
    // A tile holds the same picture, the right way up.
    let grid = FlatGrid(zoom: 4, scale: 8)
    let tile = grid.tiles(covering: CGRect(origin: lane, size: CGSize(width: 0.1, height: 0.1)))[0]
    let copy = Canvas(grid.area(tile), scale: 8)
    copy.ctx.translateBy(x: copy.area.minX, y: copy.area.maxY)
    copy.ctx.scaleBy(x: 1, y: -1)
    copy.ctx.draw(grid.paint(tile, scene: scene, art: art)!, in: CGRect(origin: .zero, size: copy.area.size))
    precondition(near(copy[lane.x, lane.y], art.surface(row[1]).colour))
    // Previews of a finished road use the same colours.
    let preview = Canvas(CGRect(x: 0, y: 0, width: 40, height: 40), scale: 4)
    FlatPainter(preview.ctx, zoom: 4, scale: 4, art: art).road([0, 20, 40, 20], width: 8, speed: 50 / 3.6)
    precondition(near(preview[20, 21], art.surface(kmh: 50).colour, by: 1))
    precondition(near(preview[20, 24 + art.kerb / 2], art.ink, by: 1) && preview[20, 30][3] == 0)
}

// An edit must leave most tiles as they are.
private func checkEdit(_ game: Game, _ map: MapPaths, _ reading: FlatReading, _ art: FlatArt) {
    let scene = FlatScene(map, reading, art: art)
    let again = FlatScene(map, FlatReading(map, after: reading)!, art: art)
    let grid = FlatGrid(zoom: 2, scale: 4)
    let tiles = grid.tiles(covering: map.overview)
    precondition(tiles.allSatisfy { scene.signature(grid.area($0)) == again.signature(grid.area($0)) })
    var moved = reading
    precondition(moved.trees.count >= 5)
    moved.trees[2] += 1
    let p = moved.trees.point(0)
    let changed = tiles.filter { scene.signature(grid.area($0)) != FlatScene(map, moved, art: art).signature(grid.area($0)) }
    precondition(!changed.isEmpty && changed.count <= 4)
    precondition(changed.contains { grid.area($0).contains(p) })
}

private func checkVehicles(_ frame: Status, _ map: MapPaths, _ reading: FlatReading, _ art: FlatArt) {
    var status = frame
    let area = CGRect(x: 0, y: 0, width: 60, height: 40)
    // A car and a truck side by side, the second one on the bridge between.
    status.vehicles = 2
    status.positions = [22, 20, 0, 0, 0, 42, 20, 0, 1, 1]
    status.motion = [20, 20, 0, 0, 0, 40, 20, 0, 0, 0]
    status.raised = []
    func draw(_ scene: FlatScene?, zoom: CGFloat = 4, blend: CGFloat = 1, alone: Bool = true) -> Canvas {
        let canvas = Canvas(area, scale: 8)
        canvas.ctx.setFillColor(art.paper)
        if !alone { canvas.ctx.fill(area) }
        FlatTraffic(canvas.ctx, zoom: zoom, art: art).draw(status, scene: scene, life: nil, blend: blend, alone: alone)
        return canvas
    }
    let open = draw(nil)
    precondition(open[19, 20][3] == 255 && open[39, 20][3] == 255 && open[30, 20][3] == 0)
    // Halfway through a tick the nose of the car is one metre back.
    precondition(draw(nil, blend: 0.5)[21.5, 20][3] == 0 && open[21.5, 20][3] > 0)
    let far = draw(nil, zoom: 1)
    let boxes = [0, 1].map { art.vehicles[$0].looks[$0].far }
    precondition(near(far[20, 20], boxes[0], by: 1) && near(far[38, 20], boxes[1], by: 1))

    // A deck over both of them. Only the truck is on it.
    let coat = RaisedDeck(level: 1, shadow: [], shadowAlpha: 0, coats: [],
        surfaces: [2, 8, 0xffffff, 0xffffff, 1, 10, 20, 50, 20, 10, 20, 50, 20], joins: [], lines: [])
    var raised = reading
    raised.decks = [coat]
    let scene = FlatScene(map, raised, art: art)
    status.raised = [1, 1, 1]
    for alone in [true, false] {
        let bridge = draw(scene, alone: alone)
        precondition(bridge[39, 20] == open[39, 20])
        precondition(alone ? bridge[19, 20][3] == 0 : near(bridge[19, 20], art.paper, by: 1), "A car shows through a deck")
    }

    // Brake lights only when stopped and close.
    status.vehicles = 1
    status.raised = []
    status.positions = [22, 20, 0, 0, 0]
    let model = art.vehicles[0]
    let light = CGPoint(x: 22 - model.length + 0.1, y: 20 - model.width / 2 + 0.4)
    let moving = draw(nil)[light.x, light.y]
    status.motion = [22, 20, 0, 0, 0]
    let lit = draw(nil)[light.x, light.y]
    precondition(lit != moving && lit[0] > 240 && lit[1] < 90)
    precondition(draw(nil, zoom: 2.9)[light.x, light.y] == moving)
}

private func checkParking(_ map: MapPaths, _ reading: FlatReading, _ art: FlatArt) {
    let scene = FlatScene(map, reading, art: art)
    guard let (id, place) = scene.parking.first(where: { $0.value.look.bays.count > 2 }) else {
        fatalError("No lot with parking in the test town")
    }
    let everywhere = CGRect(x: -10_000, y: -10_000, width: 20_000, height: 20_000)
    func life(_ people: [Float], arrivals: [Float] = [], time: Float = 0) -> StreetLife {
        StreetLife(parked: people.flatMap { [Float(id), $0] }, arrivals: arrivals, queues: [], time: time)
    }
    var parked = FlatLife()
    precondition(parked.update(life([1, 2, 3]), scene: scene, edits: scene.edits))
    precondition(!parked.update(life([1, 2, 3]), scene: scene, edits: scene.edits), "The map is drawn again for nothing")
    let before = Dictionary(uniqueKeysWithValues: parked.cars(at: 100, in: everywhere).map { ($0.paint, $0.point) })
    precondition(before.count == 3)
    // The others stay where they are when one leaves, and a new one fills the gap.
    precondition(parked.update(life([1, 3, 4]), scene: scene, edits: scene.edits))
    let after = Dictionary(uniqueKeysWithValues: parked.cars(at: 100, in: everywhere).map { ($0.paint, $0.point) })
    precondition(after[1] == before[1] && after[3] == before[3] && after[4] == before[2] && after[2] == nil)
    // Someone who has just turned in starts on the road and ends in a bay.
    let bay = place.look.bays[0].applying(place.place)
    let road = CGPoint(x: bay.x + 15, y: bay.y)
    var arriving = FlatLife()
    arriving.update(life([9], arrivals: [Float(id), 9, 0, Float(road.x), Float(road.y), 0, 50]), scene: scene, edits: scene.edits)
    let start = arriving.cars(at: 50, in: everywhere)[0].point, end = arriving.cars(at: 60, in: everywhere)[0].point
    precondition(hypot(start.x - road.x, start.y - road.y) < 0.01 && hypot(end.x - bay.x, end.y - bay.y) < 3)
    precondition(arriving.cars(at: 100, in: CGRect(x: 9_000, y: 9_000, width: 10, height: 10)).isEmpty)
}

// The people at a stop stay with it, whatever its place in the list becomes.
private func checkQueues(_ map: MapPaths, _ reading: FlatReading, _ art: FlatArt) {
    func stop(_ id: UInt32, _ index: UInt32, _ x: Float) -> BusShelter {
        BusShelter(id: id, index: index, x: x, y: 0, kerbX: x, kerbY: 5, alongX: 1, alongY: 0)
    }
    func scene(_ stops: [BusShelter], edits: UInt32) -> FlatScene {
        var reading = reading
        reading.details.shelters = stops
        reading.details.revision = edits
        return FlatScene(map, reading, art: art)
    }
    func queues(_ counts: [UInt32]) -> StreetLife { StreetLife(parked: [], arrivals: [], queues: counts, time: 0) }
    let before = scene([stop(4, 0, 10), stop(6, 1, 200)], edits: 1)
    let after = scene([stop(6, 0, 200)], edits: 2)
    var life = FlatLife()
    life.update(queues([3, 1]), scene: before, edits: 1)
    precondition(life.waiting(at: before.shelters[0]) == 3 && life.waiting(at: before.shelters[1]) == 1)
    // The first stop goes. Until the next look, the other keeps its own.
    precondition(life.waiting(at: after.shelters[0]) == 1, "Another stop shows the people of one that went")
    // A look at a newer town cannot be matched to the stops of this scene.
    life.update(queues([7]), scene: before, edits: 2)
    precondition(life.waiting(at: before.shelters[0]) == 3)
    life.update(queues([7]), scene: after, edits: 2)
    precondition(life.waiting(at: after.shelters[0]) == 7)
}
