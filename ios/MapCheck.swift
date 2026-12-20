import Foundation

func checkMap(_ source: TownMap) {
    checkMapDetail()
    let river = MapPaths(source).openingFrame
    let phone = Camera.fitting(river, in: CGRect(x: 0, y: 0, width: 402, height: 874))
    let tablet = Camera.fitting(river, in: CGRect(x: 0, y: 0, width: 1024, height: 1366))
    precondition(tablet.zoom > phone.zoom && tablet.zoom > 1.5)
    precondition(river.width * phone.zoom <= 402.001 && river.height * tablet.zoom <= 1366.001)
    let view = Camera(x: 10, y: 20, zoom: 2)
    let sheet = CGRect(x: 0, y: 350, width: 400, height: 300)
    let center = CGPoint(x: 200, y: 400)
    precondition(view.revealing(.zero, above: sheet, center: center).y == 37)
    precondition(view.revealing(CGPoint(x: 10, y: -80), above: sheet, center: center) == view)
    let side = CGRect(x: 450, y: 80, width: 350, height: 210)
    let moved = view.revealing(CGPoint(x: 40, y: 20), above: side, center: CGPoint(x: 400, y: 200))
    precondition(moved == Camera(x: 27, y: 20, zoom: 2))
    precondition(Stroke(.zero, zoom: 1).inspectionReach == 22)
    precondition(Stroke(.zero, zoom: 0.03).inspectionReach == 36)
    precondition(Stroke(.zero, zoom: 8).inspectionReach == 3)
    precondition(VehiclePose.body(zoom: 0.5).width == 8)
    precondition(VehiclePose.body(zoom: 3).width == 5)
    precondition(VehiclePose.body(zoom: 0.03).midX == -2.5)
    // Never enlarge a reduced lot. The lens can exceed the camera's
    // normal zoom limit and must fall back to the original art.
    precondition(MapPaths.lotScale(0.5) == 1)
    precondition(MapPaths.lotScale(1.01) == 3)
    precondition(MapPaths.lotScale(3.1) == 6)
    precondition(MapPaths.lotScale(6) == 6)
    precondition(MapPaths.lotScale(6.01) == nil)
    // The centre line can miss the viewport even when the kerb overlaps.
    // Include horizontal and vertical paths with zero height or width.
    var town = source
    town.roads = [2, 10, 8, 0, 0, 100, 0, 2, 10, 8, 0, 0, 0, 100]
    town.oneWay = [false, false]
    town.levels = Data([0, 0, 1, 2])
    town.surfaces = [2, 10, 8, 10, 0, 0, 100, 0, 2, 10, 8, 10, 0, 0, 0, 100,
                     2, 33, 4, 14, 20, 2, 40, 4]
    town.surfaceLevels = Data([0, 0, 1, 2, 0, 0])
    town.patchLevels = Data([1, 0])
    town.patches = [3, 0, 10, 0, 0, 0, 0, 10, 0, 0, 10, 2, 0, 10, 40, 0, 40, -4, 40, 4]
    town.markingLevels = Data([2])
    town.markings = [2, 7, 10, 0, 0, 0, 100]
    town.bridges = [2, 8, 20, 0, 40, 0]
    town.tiles = [1, 0, 0, 1000]
    town.unlocked = [0, 0, 1, 0]
    let map = MapPaths(town)
    precondition(map.bridges.first?.path.currentPoint == CGPoint(x: 40, y: 0))
    precondition(map.boundary.count == 6) // No line between the two owned tiles.
    precondition(map.ends.count == 4) // Different decks at the same coordinate stay distinct.
    town.levels = Data([0, 0, 0, 0])
    precondition(MapPaths(town).ends.count == 2)
    precondition(map.decks[0].roads == [0] && map.decks[2].roads == [1])
    precondition(map.decks[0].surfaces.map(\.width) == [4, 8])
    precondition(map.decks[0].surfaces.first?.startSpeed == 33)
    precondition(map.decks[0].surfaces.first?.endSpeed == 14)
    precondition(map.decks[2].surfaces.first?.from == 1)
    precondition(map.decks[1].patches.first?.path.contains(CGPoint(x: 2, y: 2)) == true)
    let seam = map.decks[0].patches.first!.path.boundingBox
    precondition(seam.width > 0 && seam.height == 8)
    precondition(map.decks[2].markings == [0])
    let horizontal = CGRect(x: 40, y: 5, width: 10, height: 10)
    let vertical = CGRect(x: 5, y: 40, width: 10, height: 10)
    precondition(map.roads.filter { $0.bounds.intersects(horizontal) }.count == 1)
    precondition(map.roads[1].bounds.intersects(vertical))
    precondition(!map.roads[0].bounds.intersects(vertical))
    precondition(map.markings[0].bounds.intersects(CGRect(x: 0.8, y: 10, width: 1, height: 1)))
    precondition(!map.markings[0].bounds.intersects(vertical))
    // The overview includes outlying art, the far bank and unlocked
    // ground even when the roads are all near the origin.
    town.terrain = [2, 60, 2, 0, 0, -3000, 0]
    town.tiles = [1, 0, 0, 1000]
    town.unlocked = [0, 5]
    town.trees = [200, -5000, 5]
    town.buildings = [7000, 0, .pi / 4, 1, 70, 50]
    let replacement = MapPaths(town)
    let overview = replacement.overview
    let corner = CGRect(x: 7042, y: 6, width: 1, height: 1)
    precondition(replacement.lots[0].bounds.intersects(corner))
    precondition(!replacement.lots[0].bounds.intersects(vertical))
    precondition(overview.world.contains(CGPoint(x: -3035, y: 0)))
    precondition(overview.world.contains(CGPoint(x: 0, y: 5499)))
    precondition(overview.world.contains(CGPoint(x: 200, y: -5004)))
    precondition(overview.world.contains(CGPoint(x: 7042, y: 0)))
    precondition(max(overview.pixels.width, overview.pixels.height) <= 2560)
    // A replacement snapshot can reuse the same revision and segment index.
    town.roads[4] = 50
    town.roads[6] = 50
    precondition(!MapPaths(town).roads[0].bounds.intersects(horizontal))
    precondition(map.roads[0].bounds.intersects(horizontal))
}
