import Foundation

func checkMap(_ source: TownMap) {
    checkMapDetail()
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
    town.markingLevels = Data([2])
    town.markings = [2, 7, 10, 0, 0, 0, 100]
    let map = MapPaths(town)
    precondition(map.decks[0].roads == [0] && map.decks[2].roads == [1])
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
