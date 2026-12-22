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
    checkColours(art)
    let map = MapPaths(game)
    guard let reading = FlatReading(map, after: nil) else { fatalError("The town did not move on") }
    precondition(FlatReading(MapPaths(map.snapshot), after: nil) == nil, "A picture without a game has no scenery")
    let scene = FlatScene(map, reading, art: art)
    precondition(art.grounds["grass"]!.colour == FlatArt.grass, "The first frame has another green: \(art.grounds["grass"]!.colour!)")
    checkGround(map, scene, art)
    checkPavement(map.snapshot, reading, art)
    checkDecks(map, reading, art)
    try checkRaisedJunctions(art)
    try checkRaisedLayer(art)
    checkQueues(map, reading, art)
    checkEdit(game, map, reading, art)
    checkVehicles(game.advance(steps: 0), map, reading, art)
    checkParking(map, reading, art)
    try checkGrownHome(art)
    try checkPicture(art)
}

// The small picture in a list of towns shows the painted roads, the right
// way up, and is not made for a town that changed since its map was read.
private func checkPicture(_ art: FlatArt) throws {
    let game = try testTown("target/mobile/Placed.json")
    let map = MapPaths(game)
    let image = map.picture(art: art)!
    precondition(image.width == 448 && image.height == 288)
    let town = map.openingFrame
    let scale = min(448 / town.width, 288 / town.height)
    let area = CGRect(x: town.midX - 224 / scale, y: town.midY - 144 / scale, width: 448 / scale, height: 288 / scale)
    let canvas = Canvas(area, scale: scale)
    canvas.ctx.saveGState()
    canvas.ctx.translateBy(x: area.minX, y: area.maxY)
    canvas.ctx.scaleBy(x: 1, y: -1)
    canvas.ctx.draw(image, in: CGRect(origin: .zero, size: area.size))
    canvas.ctx.restoreGState()
    let widest = map.roads.max { $0.width < $1.width }!
    var middle: CGPoint?
    widest.path.applyWithBlock { step in if step.pointee.type != .closeSubpath { middle = middle ?? step.pointee.points[0] } }
    let shades = art.surfaces.map(\.colour)
    let at = middle!
    precondition(shades.contains { near(canvas[at.x, at.y], $0, by: 60) }, "No road in the picture: \(canvas[at.x, at.y])")
    let removed = (0..<UInt32(map.roads.count)).contains { game.removeRoad(road: $0, revision: map.snapshot.revision) }
    precondition(removed && map.picture(art: art) == nil, "A picture of a town that moved on")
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
    precondition(near(preview[20, 21], art.surface(50 / 3.6).colour, by: 1))
    precondition(near(preview[20, 24 + art.kerb / 2], art.ink, by: 1) && preview[20, 30][3] == 0)
}

// The cases of `roadColour` in app/src/theme.ts. An old town can have a road
// at a speed that no road type has now.
private func checkColours(_ art: FlatArt) {
    for (kmh, like) in [(20, 30), (40, 30), (44, 50), (60, 50), (80, 50), (100, 50), (110, 50), (130, 50)] as [(Float, Float)] {
        precondition(art.surface(kmh / 3.6).colour == art.surface(like / 3.6).colour, "A road at \(kmh) km/h has another colour")
        precondition(!art.surface(kmh / 3.6).light)
    }
    let colours = [30, 50, 70, 90, 120].map { art.surface($0 / 3.6).colour }
    precondition(Set(colours).count == 5 && art.surface(120 / 3.6).light)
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
    guard let lot = scene.parking.first(where: { $0.bays.count > 4 }) else {
        fatalError("No lot with parking in the test town")
    }
    let everywhere = CGRect(x: -10_000, y: -10_000, width: 20_000, height: 20_000)
    func life(_ people: [Float], arrivals: [Float] = [], time: Float = 0) -> StreetLife {
        StreetLife(parked: people.flatMap { [Float(lot.plot), $0] }, arrivals: arrivals, queues: [], time: time)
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
    let bay = lot.bays.point(0)
    let road = CGPoint(x: bay.x + 15, y: bay.y)
    var arriving = FlatLife()
    arriving.update(life([9], arrivals: [Float(lot.plot), 9, 0, Float(road.x), Float(road.y), 0, 50]), scene: scene, edits: scene.edits)
    let start = arriving.cars(at: 50, in: everywhere)[0].point, end = arriving.cars(at: 60, in: everywhere)[0].point
    precondition(hypot(start.x - road.x, start.y - road.y) < 0.01 && hypot(end.x - bay.x, end.y - bay.y) < 3)
    precondition(arriving.cars(at: 100, in: CGRect(x: 9_000, y: 9_000, width: 10, height: 10)).isEmpty)
}

private func testTown(_ path: String) throws -> Game {
    try Town(id: UUID(), data: Data(contentsOf: URL(fileURLWithPath: path))).game
}

// Row by row, and no more than somebody asks for.
private func spots(in area: CGRect, every step: CGFloat) -> some Sequence<CGPoint> {
    stride(from: area.minY, to: area.maxY, by: step).lazy.flatMap { y in
        stride(from: area.minX, to: area.maxX, by: step).lazy.map { CGPoint(x: $0, y: y) }
    }
}

// A home that people put up themselves is no edit. Those who live there have
// a place to park all the same.
private func checkGrownHome(_ art: FlatArt) throws {
    let game = try testTown("target/mobile/Placed.json")
    game.allowAllBuildings()
    game.setFreeBuild(on: true)
    // People move here for work.
    let office = game.buildingCatalogue().first { $0.name == "Large office" }!
    let built = spots(in: MapPaths(game).overview, every: 10).contains {
        game.buildingSite(x: Float($0.x), y: Float($0.y), model: office.model, source: nil, commit: true).allowed
    }
    precondition(built, "No room for an office")
    var life = FlatLife(), last: FlatReading?
    func look() -> FlatScene {
        last = FlatReading(MapPaths(game), after: last)
        let scene = FlatScene(MapPaths(game), last!, art: art)
        let streets = game.streetLife(left: -10_000, top: -10_000, right: 10_000, bottom: 10_000)
        life.update(streets, scene: scene, edits: game.sceneryVersion().edits)
        return scene
    }
    let before = look(), version = game.sceneryVersion()
    var steps = 0
    while game.sceneryVersion().buildings == version.buildings {
        _ = game.advance(steps: 10)
        steps += 10
        precondition(steps < 20_000, "No home grew: \(game.progression().growth)")
    }
    let after = look()
    precondition(after.edits == before.edits, "The home counts as an edit")
    let old = Set(before.parking.map(\.plot))
    let homes = after.parking.filter { !old.contains($0.plot) }
    precondition(homes.count == 1 && homes[0].bays.count > 0)
    let bay = homes[0].bays.point(0), now = Double(game.advance(steps: 0).tick) / 10 + 10
    precondition(!life.cars(at: now, in: CGRect(origin: bay, size: .zero).insetBy(dx: -8, dy: -8)).isEmpty,
                 "Nobody parks at a home that grew")
}

// A road is a row of points, speed, width and speed at the end, then x, y.
private func checkPavement(_ source: TownMap, _ reading: FlatReading, _ art: FlatArt) {
    var town = source
    town.buildings = []
    town.patches = []
    town.patchLevels = Data()
    town.markings = []
    town.bridges = []
    var reading = reading
    reading.trees = []
    reading.decks = []
    reading.country = []
    reading.roadside = []
    reading.details.arrows = []
    let slow: Float = 30 / 3.6, fast: Float = 120 / 3.6
    let area = CGRect(x: 0, y: 0, width: 40, height: 40)
    func draw() -> Canvas {
        let canvas = Canvas(area, scale: 8)
        FlatPainter(canvas.ctx, zoom: 1.2, scale: 8, art: art).paint(FlatScene(MapPaths(town), reading, art: art), in: area)
        return canvas
    }
    // A strip narrower than two lanes eases one lane across, and a taper
    // changes colour. The full road covers both, whatever their speed.
    let wide = 2 * town.laneWidth
    for (width, end) in [(Float(4), fast), (wide + 1, slow)] {
        town.surfaces = [2, slow, wide, slow, 0, 20, 40, 20, 2, fast, width, end, 20, 0, 20, 40]
        let picture = draw()
        precondition(near(picture[20, 20], art.surface(slow).colour), "A strip of \(width) m lies over the road")
        precondition(!near(picture[20, 8], art.surface(slow).colour))
    }
    // Two full roads: the faster one is on top, in any order.
    town.surfaces = [2, fast, wide, fast, 20, 0, 20, 40, 2, slow, wide, slow, 0, 20, 40, 20]
    precondition(near(draw()[20, 20], art.surface(fast).colour))
    // Two square ends that only touch would show a line between them. The
    // join there can have some corners, but no width.
    town.surfaces = [2, slow, wide, slow, 0, 20, 20.03, 20, 2, slow, wide, slow, 20.03, 20, 40, 20]
    town.roads = []
    let half = wide / 2
    for corners in [[20.03, 20 - half, 20.03, 20 + half],
                    [20.03, 20 - half, 20.031, 20 - half, 20.031, 20 + half, 20.03, 20 + half]] as [[Float]] {
        town.patches = [Float(corners.count / 2), 0, slow, 20.03, 20] + corners
        town.patchLevels = Data([0])
        precondition(near(draw()[20.03, 20], art.surface(slow).colour, by: 2), "A line shows where two roads touch")
    }
    // A dead end stops where it should, with its kerb behind it.
    town.surfaces = [2, slow, wide, slow, 0, 20, 20, 20]
    town.roads = [2, wide, slow, 0, 20, 20, 20]
    town.levels = Data([0, 0])
    town.oneWay = [false]
    town.patches = [2, 0, slow, 20, 20, 20, 20 - half, 20, 20 + half]
    precondition(MapPaths(town).ends.contains { $0.x == 20 })
    precondition(near(draw()[20.2, 20], art.ink), "A dead end has no kerb")
}

// Two decks that cross above a road along x = 30.
private func checkDecks(_ map: MapPaths, _ reading: FlatReading, _ art: FlatArt) {
    let area = CGRect(x: 0, y: 0, width: 60, height: 40)
    func deck(_ level: UInt32, _ line: [Float]) -> RaisedDeck {
        let road: [Float] = [2, 8, 0xffffff, 0xffffff, Float(level)] + line + line
        return RaisedDeck(level: level, shadow: [], shadowAlpha: 0, coats: [], surfaces: road, joins: [], lines: [2, 7, 8] + line)
    }
    var raised = reading
    raised.decks = [deck(1, [10, 20, 50, 20]), deck(2, [30, 0, 30, 40])]
    // The line and the join of a deck lie on it, and under the deck above.
    let join = Coat(kind: .dots, shapes: [20, 20, 2, 30, 20, 2], colour: 0x00ff00, texture: nil, angle: 0, alpha: 1, width: 0, roundEnds: false)
    raised.decks[0].joins = [join]
    let scene = FlatScene(map, raised, art: art)
    let canvas = Canvas(area, scale: 8)
    FlatPainter(canvas.ctx, zoom: 4, scale: 8, art: art).paint(scene, in: area)
    precondition(canvas[20, 21.5] == [0, 255, 0, 255], "A join is under its own deck")
    precondition(near(canvas[33, 21.5], FlatArt.colour(0xffffff)), "A join is over the next deck")
    // Dashes, so look at some length of each line. The next deck has a line
    // of its own at 30.
    let line = (0..<10).filter { canvas[40 + CGFloat($0), 20] != [255, 255, 255, 255] }
    let under = (0..<14).filter { $0 != 6 && $0 != 7 && canvas[26.5 + CGFloat($0) / 2, 20] != [255, 255, 255, 255] }
    precondition(!line.isEmpty && under.isEmpty, "A line is under its own deck, or over the next: \(line) \(under)")

    // The edge line of a ramp is cut where its pieces meet. No gap shows.
    let whole: [Float] = [2, 1, 8, 10, 23, 50, 23], cut: [Float] = [2, 1, 8, 10, 23, 40.03, 23, 2, 1, 8, 40.03, 23, 50, 23]
    let lined = [whole, cut].map { lines in
        var one = raised
        one.decks[0].lines = lines
        let canvas = Canvas(area, scale: 8)
        FlatPainter(canvas.ctx, zoom: 4, scale: 8, art: art).paint(FlatScene(map, one, art: art), in: area)
        // The deck reaches a little over the ground at the foot of a ramp, and
        // so must its line.
        precondition(canvas[9.7, 23] == canvas[15, 23], "The edge line stops short of the foot of the ramp")
        return canvas[40.03, 23]
    }
    precondition(lined[0] == lined[1] && lined[0] != [255, 255, 255, 255], "An edge line has a gap: \(lined)")

    // The directions of a road on the ground, and of the lower deck.
    func arrow(_ level: Float, _ x: Float, _ y: Float) -> [Float] {
        [4, 1, level, x - 2, y - 1, 0, x + 2, y - 1, 0, x + 2, y + 1, 0, x - 2, y + 1, 0]
    }
    raised.details.directions = [
        HighwayDirection(road: 1, arrows: arrow(0, 30, 8) + arrow(0, 40, 20) + arrow(0, 55, 35)),
        HighwayDirection(road: 2, arrows: arrow(1, 30, 20) + arrow(1, 15, 20)),
        HighwayDirection(road: 3, arrows: arrow(2, 30, 32)),
    ]
    func directions(_ road: UInt32?) -> Canvas {
        let canvas = Canvas(area, scale: 8)
        FlatPainter(canvas.ctx, zoom: 4, scale: 8, art: art).directions(FlatScene(map, raised, art: art), of: road)
        return canvas
    }
    let all = directions(nil)
    for shown in [CGPoint(x: 55, y: 35), CGPoint(x: 15, y: 20), CGPoint(x: 30, y: 32)] { precondition(all[shown.x, shown.y][3] > 0) }
    for hidden in [CGPoint(x: 30, y: 8), CGPoint(x: 40, y: 20), CGPoint(x: 30, y: 20)] {
        precondition(all[hidden.x, hidden.y][3] == 0, "An arrow shows through the deck above it")
    }
    let one = directions(2)
    precondition(one[15, 20][3] > 0 && one[30, 20][3] == 0 && one[55, 35][3] == 0)

    // The shadow and the pillars of a deck fall on vehicles beside it, not
    // on the ground again.
    let shade = Coat(kind: .line, shapes: [2, 5, 35, 55, 35], colour: 0x2b3350, texture: nil, angle: 0, alpha: 1, width: 6, roundEnds: false)
    let pillar = Coat(kind: .line, shapes: [2, 19, 34, 19, 36], colour: 0xff0000, texture: nil, angle: 0, alpha: 1, width: 1, roundEnds: true)
    raised.decks = [deck(1, [10, 20, 50, 20])]
    raised.decks[0].shadow = [shade]
    raised.decks[0].shadowAlpha = 0.5
    raised.decks[0].coats = [pillar]
    var status = map.game!.advance(steps: 0)
    status.vehicles = 1
    status.positions = [22, 35, 0, 0, 0]
    status.motion = status.positions
    status.raised = []
    func car(_ scene: FlatScene?, alone: Bool) -> Canvas {
        let canvas = Canvas(area, scale: 8)
        canvas.ctx.setFillColor(art.paper)
        if !alone { canvas.ctx.fill(area) }
        FlatTraffic(canvas.ctx, zoom: 4, art: art).draw(status, scene: scene, life: nil, blend: 1, alone: alone)
        return canvas
    }
    let plain = car(nil, alone: true)
    for alone in [true, false] {
        let shaded = car(FlatScene(map, raised, art: art), alone: alone)
        precondition(near(shaded[19, 35], FlatArt.colour(0xff0000), by: 2), "A car is over a pillar")
        precondition(shaded[20.5, 35][1] < plain[20.5, 35][1] - 10 || shaded[20.5, 35][0] < plain[20.5, 35][0] - 10, "A car is over a shadow")
        precondition(alone ? shaded[30, 35][3] == 0 : near(shaded[30, 35], art.paper, by: 1))
    }
}

// A map layer on a road high over a street, with no road at the level between.
@MainActor
private func checkRaisedLayer(_ art: FlatArt) throws {
    let game = try testTown("target/mobile/Placed.json")
    game.unlockTools()
    game.setFreeBuild(on: true)
    func plan(_ level: Int32, _ a: CGPoint, _ b: CGPoint) -> StreetPreview? {
        let options = StreetOptions(level: level, assisted: false, shortTurn: false, radius: nil, flipped: false, slipLane: false, busLanes: 0)
        let start = StreetStart(x: Float(a.x), y: Float(a.y), level: level)
        return game.planStreet(start: start, x: Float(b.x), y: Float(b.y), reach: 4, shape: .straight, options: options).flatMap { $0.allowed ? $0 : nil }
    }
    // The first open land.
    guard let middle = spots(in: MapPaths(game).overview, every: 20).first(where: { at in
        guard let street = plan(0, CGPoint(x: at.x - 40, y: at.y), CGPoint(x: at.x + 40, y: at.y)), game.buildStreet(id: street.id) else { return false }
        if let bridge = plan(2, CGPoint(x: at.x, y: at.y - 40), CGPoint(x: at.x, y: at.y + 40)), game.buildStreet(id: bridge.id) { return true }
        _ = game.undo()
        return false
    }) else { fatalError("No open land in the test town") }
    let map = MapPaths(game)
    let scene = FlatScene(map, FlatReading(map, after: nil)!, art: art)
    precondition(scene.decks.map(\.level) == [2])
    var layer = TrafficOverlay(game: game, layer: .congestion, map: map, previous: nil, filter: nil, size: 0)
    precondition(layer.geometry.decks.keys.sorted() == [0, 2])
    let high = layer.geometry.decks[2]![0], half = layer.geometry.lines[high].width / 2
    func draw() -> Canvas {
        let canvas = Canvas(CGRect(origin: middle, size: .zero).insetBy(dx: -20, dy: -20), scale: 8)
        layer.draw(in: canvas.ctx, zoom: 8, decks: scene.decks)
        return canvas
    }
    let picture = draw()
    precondition(picture[middle.x + half + 8, middle.y][3] == 255, "The street has no colour")
    precondition(picture[middle.x + half + 1.4, middle.y][3] == 0, "The colour of the street shows on the deck")
    precondition(near(picture[middle.x, middle.y], layer.layer.scale.bands[layer.groups[high]].color))
    // The ring of the one that was found lies on the deck.
    layer.selected = high
    precondition(near(draw()[middle.x + 2, middle.y], CGColor(gray: 1, alpha: 1).converted(to: art.ink.colorSpace!, intent: .defaultIntent, options: nil)!))
}

// Where raised roads meet, the middle is a join and no road. Nothing on the
// ground may show through any of it.
private func checkRaisedJunctions(_ art: FlatArt) throws {
    let game = try testTown("app/src/towns/playtests/level-100.json")
    game.setFreeBuild(on: true)
    // Two viaducts that cross on open land.
    let options = StreetOptions(level: 1, assisted: true, shortTurn: false, radius: nil, flipped: false, slipLane: false, busLanes: 0)
    func build(_ a: CGPoint, _ b: CGPoint) -> Bool {
        let start = StreetStart(x: Float(a.x), y: Float(a.y), level: 1)
        guard let plan = game.planStreet(start: start, x: Float(b.x), y: Float(b.y), reach: 4, shape: .straight, options: options),
              plan.allowed else { return false }
        return game.buildStreet(id: plan.id)
    }
    let edge = MapPaths(game).overview
    let middle = CGPoint(x: edge.midX, y: edge.maxY - 150)
    precondition(build(CGPoint(x: middle.x - 80, y: middle.y), CGPoint(x: middle.x + 80, y: middle.y)))
    precondition(build(CGPoint(x: middle.x, y: middle.y - 80), CGPoint(x: middle.x, y: middle.y + 80)))
    let map = MapPaths(game)
    let reading = FlatReading(map, after: nil)!
    let scene = FlatScene(map, reading, art: art)
    var status = game.advance(steps: 0)
    status.vehicles = 1
    status.raised = []
    var checked = 0
    for (deck, level) in zip(reading.decks, scene.decks) {
        let roads = level.surfaces.items.map {
            $0.path.copy(strokingWithWidth: $0.width + 3.5, lineCap: .butt, lineJoin: .round, miterLimit: 1)
        }
        for coat in deck.joins where coat.kind == .fill {
            var i = 0
            while i < coat.shapes.count {
                let next = i + 1 + 2 * Int(coat.shapes[i])
                let join = coat.shapes[(i + 1)..<next].linePath, box = join.boundingBox
                i = next
                // The first place in the join that no road reaches.
                guard let place = spots(in: box, every: 0.5).first(where: { at in join.contains(at) && !roads.contains { $0.contains(at) } })
                else { continue }
                status.positions = [Float(place.x) + 2, Float(place.y), 0, 0, 0]
                status.motion = status.positions
                let canvas = Canvas(CGRect(origin: place, size: .zero).insetBy(dx: -8, dy: -8), scale: 4)
                FlatTraffic(canvas.ctx, zoom: 4, art: art).draw(status, scene: scene, life: nil, blend: 1, alone: true)
                precondition(canvas[place.x, place.y][3] == 0, "A car shows on a junction of deck \(level.level) at \(place)")
                checked += 1
            }
        }
    }
    precondition(checked > 0, "No raised junction is larger than its roads")
    // Where the two cross, their shadows do too.
    let area = CGRect(origin: middle, size: .zero).insetBy(dx: -70, dy: -70)
    checkShadows(reading, scene, area, art)
    checkHidden(status, scene, area, art)
}

// Many shadows of a deck are one picture, no darker where two fall.
private func checkShadows(_ reading: FlatReading, _ scene: FlatScene, _ area: CGRect, _ art: FlatArt) {
    for (raw, deck) in zip(reading.decks, scene.decks) where raw.level == 1 {
        let one = Canvas(area, scale: 3), other = Canvas(area, scale: 3)
        for canvas in [one, other] {
            canvas.ctx.setFillColor(art.paper)
            canvas.ctx.fill(area)
        }
        FlatPainter(one.ctx, zoom: 3, scale: 3, art: art).shade(by: deck, on: [FlatScene.box(area)])
        other.ctx.setAlpha(CGFloat(raw.shadowAlpha))
        other.ctx.beginTransparencyLayer(auxiliaryInfo: nil)
        other.ctx.setLineJoin(.round)
        for coat in raw.shadow {
            let colour = FlatArt.colour(Int(coat.colour!))
            other.ctx.setFillColor(colour)
            other.ctx.setStrokeColor(colour)
            other.ctx.setLineWidth(CGFloat(coat.width))
            for (range, box) in FlatScene.Coat(coat).shapes.all {
                if coat.kind == .dots { other.ctx.fillEllipse(in: box); continue }
                other.ctx.addPath(coat.shapes[(range.lowerBound + 1)..<range.upperBound].linePath)
                other.ctx.drawPath(using: coat.kind == .line ? .stroke : .fill)
            }
        }
        other.ctx.endTransparencyLayer()
        // The legs lie over the shadow, and edges can differ by a pixel.
        var off = 0, dark = 0
        for x in stride(from: area.minX + 0.5, to: area.maxX, by: 1) {
            for y in stride(from: area.minY + 0.5, to: area.maxY, by: 1) {
                let (a, b) = (one[x, y], other[x, y])
                if b[0] < 240 { dark += 1 }
                let leg = deck.pillars.contains { !$0.shapes.indices(in: FlatScene.box(CGRect(x: x, y: y, width: 0, height: 0))).isEmpty }
                if !leg, abs(a[0] - b[0]) > 3 { off += 1 }
            }
        }
        precondition(dark > 500 && off < dark / 50, "The shadow of deck \(raw.level) differs at \(off) of \(dark) places")
    }
}

// Of a field full of cars, nothing may be left on a deck, at any zoom.
private func checkHidden(_ frame: Status, _ scene: FlatScene, _ area: CGRect, _ art: FlatArt) {
    var status = frame
    status.positions = stride(from: area.minX, to: area.maxX, by: 7).flatMap { x in
        stride(from: area.minY, to: area.maxY, by: 7).flatMap { y in [Float(x), Float(y), Float(x + y), 0, 0] }
    }
    status.motion = status.positions
    status.vehicles = UInt32(status.positions.count / VehiclePose.stride)
    for zoom in [0.3, 0.7, 1.5, 4] as [CGFloat] {
        let canvas = Canvas(area, scale: 4)
        FlatTraffic(canvas.ctx, zoom: zoom, art: art).draw(status, scene: scene, life: nil, blend: 1, alone: true)
        let before = canvas.ctx.makeImage()!.dataProvider!.data!
        precondition((before as Data).contains { $0 != 0 })
        for deck in scene.decks { canvas.ctx.wipe(deck.cover.visible(FlatScene.box(canvas.area))) }
        let after = canvas.ctx.makeImage()!.dataProvider!.data!
        let left = zip(before as Data, after as Data).reduce(0) { $0 + (abs(Int($1.0) - Int($1.1)) > 24 ? 1 : 0) }
        precondition(left < 40, "\(left) values are left on the decks at zoom \(zoom)")
    }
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
