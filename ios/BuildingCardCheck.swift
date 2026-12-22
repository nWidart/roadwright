import Foundation

private let home: Float = 0, shop: Float = 3, farm: Float = 9

private extension Session {
    // The card of the first building of a model that `test` likes.
    func card(_ model: Float, where test: (InspectionDetail) -> Bool = { _ in true }) async -> InspectionDetail {
        let rows = map!.snapshot.buildings
        for i in stride(from: 0, to: rows.count, by: 6) where rows[i + 3] == model {
            inspect(.map(x: rows[i], y: rows[i + 1], reach: 1))
            await waitForInput()
            if let detail = inspector.detail, test(detail) { return detail }
        }
        preconditionFailure("No such building")
    }
}

// The words and the people on the card of a building in a made-up town, and
// the freight route behind a noise letter.
extension Check {
    @MainActor
    static func checkBuildingCards(root: URL, input: String) async throws {
        checkPeopleOrder()
        let session = Session(store: TownStore(directory: root))
        session.load(.restore(try grownTown("day-12", beside: input)))
        await session.waitForInput()
        session.playing = false

        let detail = await session.card(shop)
        let notes = detail.frame.building!
        precondition(detail.summary == notes.summary)
        precondition(notes.summary.contains("jobs filled") && notes.summary.hasSuffix("on site"))
        precondition(notes.capacity.count == 3 && !notes.reason.isEmpty && !notes.verdict.isEmpty)
        precondition(detail.people.count == notes.people.count && !detail.places.isEmpty)
        let gives = await session.card(farm).frame.building!.emissions
        precondition(gives.hasPrefix("Emissions now · "))
        let nothing = await session.card(home).frame.building!.emissions
        precondition(nothing.isEmpty)

        await checkBusReach(session)
        try await checkNoiseLetter(session)
        await checkWorkersStay(session)
    }

    private static func checkPeopleOrder() {
        var order = PeopleOrder()
        order.show(["a", "b", "c"], of: "shop")
        precondition(order.ids == ["a", "b", "c"])
        order.show(["d", "c", "a"], of: "shop")
        precondition(order.ids == ["a", "c", "d"])
        order.show(["c", "a"], of: "home")
        precondition(order.ids == ["c", "a"])
    }

    // The order stays while the clock runs, and on the way back from one of
    // the people, also once Rust ranks them another way.
    @MainActor
    private static func checkWorkersStay(_ session: Session) async {
        let card = await session.card(shop) { $0.people.count > 2 }
        func ranked() -> [String] { session.inspector.detail!.frame.building!.people.map(\.id) }
        let rows = card.people.map(\.id)
        precondition(rows == ranked())
        for _ in 1...24 {
            session.inspectPerson(rows.last!)
            await session.waitForInput()
            let end = session.status!.tick + 150
            session.playing = true
            await session.play { deadline in
                if session.status!.tick >= end { session.playing = false }
                return deadline
            }
            session.backToBuilding()
            await session.waitForInput()
            precondition(session.inspector.detail!.people.map(\.id) == rows)
            if ranked() != rows { return }
        }
        preconditionFailure("Rust never ranked them another way")
    }

    @MainActor
    private static func checkBusReach(_ session: Session) async {
        let card = await session.card(home) { !$0.people.isEmpty }
        // It waits for its turn behind what is queued.
        var order = [String]()
        session.queueLand {
            try await Task.sleep(for: .milliseconds(100))
            order.append("before")
        }
        let reach = await session.busReach(of: card.building!)!
        order.append("reach")
        precondition(order == ["before", "reach"])
        precondition(reach.access.hasPrefix("No link ") && reach.commuting.hasSuffix("on bus"))
    }

    @MainActor
    private static func checkNoiseLetter(_ session: Session) async throws {
        // A letter about a drive tells the rule of a numbered town.
        let drive = session.letters.open.first { $0.needed > 0 }!
        precondition(drive.progress.contains("reliable trips to work") && drive.guidance == drive.pinNote)
        precondition(drive.count + " " + drive.rule == drive.progress && !drive.rule.isEmpty)
        session.inspector.toggleRoute()
        precondition(!session.inspector.routeOnly)

        let letter = session.letters.open.first { $0.said.contains("noise") }!
        // Found from home, the card is about the resident and the letter.
        session.inspect(.entity(id: letter.writer))
        await session.waitForInput()
        precondition(session.selectedLetter?.writer == letter.writer && session.pickedLetter == nil)
        let resident = session.inspector.detail!
        precondition(resident.frame.noiseRoute.count >= 4 && resident.frame.usual.count >= 4)
        precondition(resident.dashes.boundingBox == resident.frame.usual.path(0, resident.frame.usual.count / 2).boundingBox)
        precondition(session.mapMarks.isEmpty)
        session.inspector.toggleRoute()
        precondition(!session.inspector.routeOnly)

        session.readMark(.envelope(letter))
        await session.waitForInput()
        let route = session.inspector.detail!.frame.noiseRoute
        precondition(route.count >= 4 && session.inspector.expanded)
        precondition(session.pickedLetter?.writer == letter.writer)
        precondition(session.inspector.detail!.dashes.boundingBox == route.path(0, route.count / 2).boundingBox)

        precondition(session.mapMarks.map(\.at) == [route.point(0), route.point(route.count - 2)])

        let center = CGPoint(x: 180, y: 400)
        // The card moves off the pin, not off the writer.
        let view = Camera(x: letter.pin.x, y: letter.pin.y - 100, zoom: 1)
        let covering = CGRect(x: 8, y: 400, width: 344, height: 320)
        precondition(session.revealing(view, above: covering, center: center).y == letter.pin.y + 24)
        session.toggleFollowing()
        session.inspector.toggleRoute()
        precondition(session.inspector.routeOnly && !session.inspector.expanded && !session.inspector.following)

        // The whole route fits above the card, or beside it in landscape, on
        // both maps.
        let orbit = OrbitCamera(camera: view)
        let turned = OrbitInspection(camera: orbit, center: center, map: session.map!).basis
        for (sheet, center) in [(CGRect(x: 8, y: 640, width: 344, height: 80), center),
                                (CGRect(x: 420, y: 200, width: 360, height: 100), CGPoint(x: 400, y: 180))] {
            for basis in [CGAffineTransform.identity, turned] {
                let camera = session.showingRoute(session.camera!, above: sheet, center: center, basis: basis)
                for i in stride(from: 0, to: route.count, by: 2) {
                    let from = CGPoint(x: route.point(i).x - camera.x, y: route.point(i).y - camera.y).applying(basis)
                    let at = CGPoint(x: center.x + from.x * camera.zoom, y: center.y + from.y * camera.zoom)
                    precondition(at.x >= 39 && at.x <= max(sheet.maxX, 2 * center.x) && at.y >= 89)
                    precondition(at.y < sheet.minY || at.x < sheet.minX)
                }
            }
        }
        // It fits again as the card folds, but not after a pan.
        let sheet = CGRect(x: 8, y: 600, width: 344, height: 120)
        let camera = session.revealing(session.camera!, above: sheet, center: center)
        session.inspector.routeView = camera
        precondition(session.revealing(camera, above: sheet.insetBy(dx: 0, dy: 20), center: center) != camera)
        let panned = Camera(x: 0, y: 0, zoom: 1)
        precondition(session.revealing(panned, above: sheet, center: center) == panned)

        session.inspector.toggleRoute()
        precondition(!session.inspector.routeOnly && session.inspector.expanded)
        // Without freight to show the letter comes back by itself.
        session.inspector.toggleRoute()
        var bare = session.inspector
        let other = await session.card(home)
        bare.receive(other, for: bare.request!)
        precondition(!bare.routeOnly && bare.expanded && session.inspector.letterWriter == nil)
        precondition(session.mapMarks.isEmpty)
    }
}
