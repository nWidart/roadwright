import CoreGraphics
import Foundation

// The towns that android/grown.mjs made, for both phones.
func grownTown(_ name: String, beside input: String) throws -> Data {
    let folder = URL(fileURLWithPath: input).deletingLastPathComponent().appendingPathComponent("grown")
    return try Data(contentsOf: folder.appendingPathComponent(name + ".json"))
}

private let far = LandTile(x: -1, y: 1)
private let mine = LandTile(x: -1, y: -1)
// An empty tile that the town of level 4 owns.
private let spare = LandTile(x: 0, y: 1)
private let north = LandTile(x: 0, y: -1)

@MainActor
private struct LandTown {
    let session: Session
    var heard = Heard()

    final class Heard { var cues = [GameCue]() }

    init(_ name: String, root: URL, input: String) async throws {
        session = Session(store: TownStore(directory: root.appendingPathComponent(UUID().uuidString)))
        session.load(.restore(try grownTown(name, beside: input)))
        await session.waitForInput()
        session.playing = false
        session.openLand()
        await session.waitForInput()
        session.cue = { [heard] in heard.cues.append($0) }
        precondition(session.land.scouts == true)
    }

    var owned: Set<LandTile> { LandTile.tiles(session.map!.snapshot.unlocked) }
    var card: LandScout? { session.land.scout }

    func scout(_ tile: LandTile) async {
        session.scoutLand(tile)
        await session.waitForInput()
        precondition(card?.tile == tile)
    }

    // Give back `tile` for the scouted one, `taps` times.
    func swap(_ tile: LandTile, taps: Int = 1) async {
        let card = card!
        let old = card.swaps.first { $0.x == tile.x && $0.y == tile.y }!
        for _ in 0..<taps { session.changeLand(.exchange(old), on: card) }
        await session.waitForInput()
    }

    func tap(_ action: LandAction, _ taps: Int = 2) async {
        for _ in 0..<taps { if let card { session.changeLand(action, on: card) } }
        await session.waitForInput()
    }
}

extension Session {
    // Set the areas of the town from JSON, as an edit that Undo knows.
    fileprivate func applyPlan(_ areas: String) {
        queueLand { [self] in
            let done = map!.game!.setAreas(data: areas, revision: map!.snapshot.revision)
            precondition(done.isEmpty)
            try await finishLand(undoable: true) {}
        }
    }
}

extension Check {
    @MainActor
    static func checkLand(root: URL, input: String) async throws {
        try await checkScouting(root, input)
        try await checkPurchase(root, input)
        try await checkExchange(root, input)
        try await checkLateTaps(root, input)
        try await checkUndoneExchange(root, input)
        try await checkLandChanges(root, input)
        try await checkUndoneRelief(root, input)
        try await checkSiteRoom(root, input)
    }

    // The town needs its mine again after the undo, so the way out comes back.
    @MainActor
    static func checkUndoneRelief(_ root: URL, _ input: String) async throws {
        let town = try await LandTown("last-token", root: root, input: input)
        let session = town.session
        await town.scout(far)
        await town.tap(.buy, 1)
        let relief = town.card!.relief!
        await town.swap(far)
        session.closeLand()
        session.openLand()
        await session.waitForInput()
        precondition(town.card == nil && session.openedLand?.swapped == true)
        session.undoExchange()
        await session.waitForInput()
        precondition(town.card?.relief == relief && !session.land.busy)
    }

    // The dot, its name and its street show clear of the card and the bars, on
    // both maps, in any size of screen, until the player moves the map.
    @MainActor
    static func checkSiteRoom(_ root: URL, _ input: String) async throws {
        let town = try await LandTown("last-token", root: root, input: input)
        let session = town.session
        await town.scout(mine)
        let site = town.card!.sites[0]
        let screens = [(CGSize(width: 402, height: 874), CGRect(x: 16, y: 540, width: 370, height: 170)),
                       (CGSize(width: 874, height: 402), CGRect(x: 480, y: 130, width: 324, height: 180)),
                       (CGSize(width: 1180, height: 820), CGRect(x: 405, y: 560, width: 370, height: 113))]
        for (size, card) in screens {
            for basis in [CGAffineTransform.identity, CGAffineTransform(a: 0.7, b: 0.4, c: -0.7, d: 0.4, tx: 0, ty: 0)] {
                for zoom in [0.3, 2, 8] {
                    session.mapSize = size
                    session.updateOverlayZoom(zoom, basis: basis)
                    session.camera = Camera(x: 0, y: 0, zoom: zoom)
                    session.locate(site)
                    session.showSite(beside: card)
                    let camera = session.camera!
                    func screen(_ point: CGPoint) -> CGPoint {
                        let at = CGPoint(x: point.x - camera.x, y: point.y - camera.y).applying(basis)
                        return CGPoint(x: size.width / 2 + at.x * camera.zoom, y: size.height / 2 + at.y * camera.zoom)
                    }
                    let at = screen(site.point), radius = max(10 * camera.zoom, 7)
                    // Two lines of the largest text below the dot.
                    var mark = CGRect(x: at.x - 115, y: at.y - radius, width: 230, height: 2 * radius + 64)
                    for i in stride(from: 0, to: site.street.count, by: 2) {
                        mark = mark.union(CGRect(origin: screen(site.street.point(i)), size: .zero))
                    }
                    precondition(!mark.intersects(card) && mark.minY >= 56 && mark.minX >= 0 && mark.maxX <= size.width)
                    precondition(mark.maxY < card.maxY)
                    // Another size of the card fits it again, but not after a pan.
                    session.showSite(beside: card.offsetBy(dx: -10, dy: -10))
                    precondition(session.camera != camera)
                    session.camera = Camera(x: 5, y: 5, zoom: 1)
                    session.showSite(beside: card)
                    precondition(session.camera == Camera(x: 5, y: 5, zoom: 1))
                }
            }
        }
        // The mark on the map comes and goes with the site.
        precondition(session.mapMarks == [MapMark(label: site.label, at: site.point)])
        session.hideSite()
        precondition(session.mapMarks.isEmpty)
        session.locate(site)
        session.applyPlan("[]")
        await session.waitForInput()
        precondition(session.mapMarks.isEmpty)
    }

    @MainActor
    private static func checkScouting(_ root: URL, _ input: String) async throws {
        let town = try await LandTown("last-token", root: root, input: input)
        let session = town.session
        precondition(town.card == nil)
        await town.scout(far)
        precondition(town.card!.title == "Tile (-1, 1)" && far.coordinates == "(-1, 1)")
        precondition(town.card!.warning.map { LandTile(x: $0.x, y: $0.y) } == mine)
        session.scoutLand(far)
        await session.waitForInput()
        precondition(town.card == nil)
        // A tile that is not next to the town has no card.
        session.scoutLand(LandTile(x: 2, y: 2))
        await session.waitForInput()
        precondition(town.card == nil && session.map!.tileTokens == 1)

        // A site shows above the middle, clear of its card, also when the map
        // is turned and tilted. The card is there again on the way back.
        await town.scout(mine)
        let site = town.card!.sites[0]
        for basis in [CGAffineTransform.identity, CGAffineTransform(a: 0.7, b: 0.4, c: -0.7, d: 0.4, tx: 0, ty: 0)] {
            session.updateOverlayZoom(1, basis: basis)
            session.toggleMenu()
            session.locate(site)
            precondition(session.bar == .play && session.landSite == site)
            let camera = session.camera!
            let shift = CGPoint(x: site.point.x - camera.x, y: site.point.y - camera.y).applying(basis)
            precondition(abs(shift.x) < 0.01 && abs(shift.y * camera.zoom + 60) < 0.01 && camera.zoom >= 1.5)
        }
        session.closeLand()
        session.openLand()
        await session.waitForInput()
        precondition(session.landSite == nil && town.card?.tile == mine)
        // Without a site on the map, the sheet starts afresh.
        session.openLand()
        await session.waitForInput()
        precondition(town.card == nil && session.error == nil)
    }

    // The last token goes to a tile without a mine. Take the land advance.
    @MainActor
    private static func checkPurchase(_ root: URL, _ input: String) async throws {
        let town = try await LandTown("last-token", root: root, input: input)
        let session = town.session
        let before = town.owned
        await town.scout(far)
        let card = town.card!
        session.changeLand(.buy, on: card)
        precondition(session.land.busy)
        session.changeLand(.buy, on: card)
        await session.waitForInput()
        precondition(!session.land.busy && session.saved && town.owned == before.union([far]))
        precondition(session.openedLand?.tile == far && session.openedLand?.swapped == false)
        precondition(town.heard.cues.filter { $0 == .unlock }.count == 1 && session.land.refusal.isEmpty)
        // Undo cannot take a purchase back.
        precondition(!session.canUndo)
        let relief = town.card!.relief!
        precondition(town.card!.tile == mine)
        // The card of another tile leaves the way out open.
        await town.scout(LandTile(x: 1, y: 1))
        precondition(town.card!.relief == nil)
        await town.scout(mine)
        precondition(town.card!.relief == relief)
        await town.tap(.advance)
        precondition(town.owned == before.union([far, mine]) && town.card == nil && session.landSite == relief.site)
        // Opened again, the sheet offers the site in place of the mark.
        session.closeLand()
        session.openLand()
        await session.waitForInput()
        precondition(session.landSite == nil && session.land.guide == relief.site)
        await town.scout(LandTile(x: 1, y: 1))
        precondition(town.card!.balance == "0 tokens available · 1 token owed" && town.card!.owed == 1)
        // Without a token, the next level goes to the debt.
        precondition(session.map!.tileTokens == 0)
        precondition(session.map!.snapshot.landDebt == "The next city level repays the token your town owes.")
    }

    @MainActor
    private static func checkExchange(_ root: URL, _ input: String) async throws {
        let town = try await LandTown("last-token", root: root, input: input)
        let session = town.session
        await town.scout(far)
        await town.tap(.buy, 1)
        let before = town.owned
        let site = town.card!.relief!.site
        await town.swap(far, taps: 2)
        precondition(town.owned == before.subtracting([far]).union([mine]))
        precondition(session.canUndo && session.openedLand!.swapped && session.openedLand!.tile == mine)
        precondition(session.landSite == site && session.land.refusal.isEmpty)
        session.undo()
        await session.waitForInput()
        precondition(town.owned == before && session.openedLand == nil && session.landSite == nil)
        // The two taps made one edit.
        precondition(!session.canUndo)
        session.redo()
        await session.waitForInput()
        precondition(town.owned.contains(mine) && session.error == nil)
    }

    // The button stays on screen until the town without the exchange shows,
    // and an older edit waits behind it.
    @MainActor
    private static func checkUndoneExchange(_ root: URL, _ input: String) async throws {
        let town = try await LandTown("level-4", root: root, input: input)
        let session = town.session
        let before = town.owned
        session.applyPlan(#"[{"id":1,"name":"West","parent":0,"market":0,"cells":[[0,0]]}]"#)
        await session.waitForInput()
        await town.scout(north)
        await town.swap(spare)
        precondition(town.owned == before.subtracting([spare]).union([north]))
        session.undoExchange()
        precondition(session.land.busy)
        session.undoExchange()
        // A tap while the game saves the town finds it already undone.
        while session.map!.snapshot.unlocked.isEmpty || town.owned != before { await Task.yield() }
        session.undoExchange()
        await session.waitForInput()
        precondition(town.owned == before && session.map!.townPins.map(\.name) == ["West"])
        precondition(session.canUndo && !session.land.busy && session.error == nil)

        // An edit already in the queue goes on top of the exchange. Both stay.
        await town.scout(north)
        await town.swap(spare)
        session.applyPlan("[]")
        session.undoExchange()
        await session.waitForInput()
        precondition(town.owned == before.subtracting([spare]).union([north]) && session.map!.townPins.isEmpty)
        session.undo()
        session.undo()
        await session.waitForInput()
        precondition(town.owned == before && session.map!.townPins.map(\.name) == ["West"])

        // Land bought beyond the exchanged tile is for good, and then the
        // exchange is too. The player reads why.
        await town.scout(north)
        await town.swap(spare)
        await town.scout(LandTile(x: 0, y: -2))
        await town.tap(.buy, 1)
        let owned = town.owned
        precondition(session.canUndo && owned.contains(LandTile(x: 0, y: -2)))
        session.undo()
        await session.waitForInput()
        precondition(session.error == "The tile is in use or would cut off another tile." && town.owned == owned)
    }

    @MainActor
    private static func checkLateTaps(_ root: URL, _ input: String) async throws {
        let town = try await LandTown("last-token", root: root, input: input)
        let session = town.session
        let before = town.owned
        await town.scout(far)
        let shown = town.card!
        // The card of another tile is on its way.
        session.scoutLand(LandTile(x: 1, y: 1))
        session.changeLand(.buy, on: shown)
        await session.waitForInput()
        precondition(town.card?.tile == LandTile(x: 1, y: 1) && town.owned == before && !session.land.busy)
        // The town changes with the purchase already in the queue.
        await town.scout(far)
        let revision = town.card!.revision
        session.applyPlan("[]")
        session.changeLand(.buy, on: town.card!)
        await session.waitForInput()
        precondition(session.land.refusal == "The town changed. Scout the tile again." && session.error == nil)
        precondition(town.card!.tile == far && town.card!.revision > revision && session.openedLand == nil)
        precondition(town.owned == before && town.heard.cues.last == .refused)
        // The next try works, and clears the reason.
        await town.tap(.buy, 1)
        precondition(town.owned == before.union([far]) && session.land.refusal.isEmpty)
        // A tap for a card that has gone does nothing.
        session.changeLand(.buy, on: shown)
        await session.waitForInput()
        precondition(town.owned == before.union([far]) && !session.land.busy)
    }

    // An edit takes the mark off the map, and another town starts afresh.
    @MainActor
    private static func checkLandChanges(_ root: URL, _ input: String) async throws {
        let town = try await LandTown("last-token", root: root, input: input)
        let session = town.session
        await town.scout(mine)
        let stale = town.card!.revision
        session.applyPlan("[]")
        await session.waitForInput()
        // The new map asks for a new card.
        await session.waitForInput()
        precondition(town.card!.tile == mine && town.card!.revision > stale)
        session.locate(town.card!.sites[0])
        session.closeLand()
        session.applyPlan("[]")
        await session.waitForInput()
        precondition(session.landSite == nil && town.card == nil)
        session.load(.restore(try Data(contentsOf: URL(fileURLWithPath: input))))
        await session.waitForInput()
        precondition(session.land.scouts == nil)
        session.openLand()
        await session.waitForInput()
        precondition(session.land.scouts == false)
        session.scoutLand(LandTile(x: 1, y: 0))
        await session.waitForInput()
        precondition(town.card == nil && session.error == nil)
    }
}
