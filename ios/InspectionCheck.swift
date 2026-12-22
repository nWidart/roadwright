import Foundation

extension Check {
    @MainActor
    static func checkInspection(store: TownStore, input: Data) async throws {
        let start = CGPoint(x: 25, y: 40)
        var tap = IdleTap(start)
        precondition(tap.accepts(CGPoint(x: 29, y: 42)))
        precondition(!tap.accepts(CGPoint(x: 32, y: 40)))
        precondition(!tap.accepts(start)) // A pan returned to its starting point.
        tap = IdleTap(start)
        tap.cancel()
        precondition(!tap.accepts(start)) // The second finger already lifted.

        let town = try store.add(input)
        let bridge = town.game.previewStreet(
            startX: 130, startY: 400, x: 370, y: 400, reach: 12, shape: .straight)!
        precondition(town.game.buildStreet(id: bridge.id))
        // The first car has just reached the bridge. Earlier traffic is freight.
        _ = town.game.advance(steps: 449)
        try store.save(town)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        let camera = session.camera
        let home = CGPoint(x: 115, y: 305)
        let road = CGPoint(x: 250, y: 400)
        func pick(_ point: CGPoint) { session.inspect(.map(x: Float(point.x), y: Float(point.y), reach: 16)) }
        pick(road)
        await session.waitForInput()
        precondition(session.inspector.detail?.title == "Road traffic")
        precondition(session.inspector.detail!.frame.route.count >= 4)
        precondition(!session.inspector.following && session.camera == camera)

        let id = session.inspector.detail!.frame.road!.road
        session.inspect(.road(road: id, x: 250, y: 400))
        await session.waitForInput()
        precondition(session.inspector.pickedPoint == road)
        let request = session.inspector.request
        for layer in MapLayer.allCases {
            session.showLayer(layer)
            await session.waitForInput()
            precondition(session.overlay?.layer == layer && session.inspector.request == request)
            precondition(session.inspector.detail?.frame.road?.road == id && session.camera == camera)
        }
        session.showLayer(nil)
        await session.waitForInput()
        precondition(session.inspector.request == request && session.camera == camera)

        pick(home)
        await session.waitForInput()
        let building = session.inspector.detail!.building!
        precondition(building.kind == "home" && !building.needs.isEmpty)
        let words = session.inspector.detail!.frame.building!
        precondition(words.mood == .pending && session.inspector.detail!.summary == words.summary)
        // The card shows the building as the map does.
        let looks = session.map!.snapshot.orbit!.designs
        precondition(Set(looks).count > 1 && session.map!.lots.contains {
            CGPoint(x: CGFloat($0.plot.x), y: CGFloat($0.plot.y)) == building.at
        })
        for (lot, look) in zip(session.map!.lots, looks) {
            precondition(session.map!.design(at: CGPoint(x: CGFloat(lot.plot.x), y: CGFloat(lot.plot.y))) == look)
        }
        session.inspectPerson(building.people.first!.id)
        await session.waitForInput()
        precondition(session.inspector.detail!.frame.marks.count >= 6)
        session.backToBuilding()
        await session.waitForInput()
        precondition(session.inspector.detail?.building?.id == building.id)
        precondition(session.inspector.expanded && session.inspector.people)
        precondition(!session.inspector.needsRefresh(from: 445, to: 449))
        precondition(session.inspector.needsRefresh(from: 449, to: 451))

        session.playing = true
        let status = session.status!
        let i = stride(from: 0, to: status.positions.count, by: 5).first { status.positions[$0 + 4] == 0 }!
        pick(status.positions.point(i))
        await session.waitForInput()
        let driver = session.inspector.detail!
        precondition(driver.frame.vehicle == UInt32(i / 5) && driver.frame.route.count >= 4)
        precondition(driver.position(in: status, blend: 0) == status.motion.point(i))
        precondition(session.playing && session.camera == camera)
        session.toggleFollowing()
        precondition(session.inspector.following && session.camera!.x == status.positions.point(i).x)
        var wakes = 0
        await session.play { deadline in
            wakes += 1
            if wakes == 2 { session.playing = false }
            return deadline
        }
        let next = session.status!
        let here = session.inspector.detail!.position(in: next, blend: 1)!
        precondition(next.tick == 450 && session.camera!.x == here.x && session.camera!.y == here.y)
        precondition(session.inspector.detail!.frame.route != driver.frame.route)
        precondition(session.inspector.detail!.position(in: next, blend: 0) == status.positions.point(i))
        precondition(session.inspector.needsRefresh(from: 450, to: 451))
        session.stopFollowing()
        precondition(!session.inspector.following && session.inspector.detail != nil)
        pick(.zero)
        await session.waitForInput()
        precondition(session.inspector.detail == nil)

        pick(road)
        pick(home)
        await session.waitForInput()
        precondition(session.inspector.detail?.building?.id == building.id && !session.inspector.people)
        session.toggleMenu()
        session.toggleMenu()
        await session.waitForInput()
        precondition(session.inspector.detail == nil)
        pick(road)
        session.dismissInspection()
        await session.waitForInput()
        precondition(session.inspector.detail == nil)
        pick(home)
        session.street()
        pick(road)
        await session.waitForInput()
        precondition(session.inspector.detail == nil && session.start == nil && session.error == nil)
        session.stopDrawing()
        pick(road)
        await session.waitForInput()
        session.load(.resume)
        await session.waitForInput()
        precondition(session.inspector.detail == nil)
        pick(home)
        await session.waitForInput()
        session.moveInspectedBuilding()
        await session.waitForInput()
        precondition(session.buildingTool == .move && session.selection?.key == building.id)
        precondition(session.inspector.detail == nil && !session.playing)
        session.stopDrawing()
        pick(home)
        await session.waitForInput()
        let intact = session.map!.snapshot
        session.demolishInspectedBuilding()
        await session.waitForInput()
        precondition(session.bar == .removeRoad && session.selection?.key == building.id)
        precondition(session.removal == nil && session.inspector.detail == nil)
        session.backRoad()
        session.removeSelected()
        await session.waitForInput()
        precondition(session.selection == nil && session.map!.snapshot.buildings == intact.buildings)

        precondition(session.bar == .play && session.inspector.detail?.building?.id == building.id)
        precondition(!session.inspector.expanded && !session.inspector.people)
        session.removeRoads()
        // At this zoom the street next to the home is also within reach.
        let plot = Stroke(home, zoom: 0.5)
        precondition(town.game.roadRemoval(x: 115, y: 305, reach: plot.reach) != nil)
        session.touch(plot, ended: false)
        await session.waitForInput()
        precondition(session.plotPreview?.key == building.id && session.removalPreview == nil)
        session.removeSelected()
        session.cancelTouch()
        await session.waitForInput()
        precondition(session.plotPreview == nil && session.map!.snapshot.buildings == intact.buildings)
        session.touch(plot, ended: true)
        await session.waitForInput()
        precondition(session.selection?.key == building.id && session.removal == nil)
        session.backRoad()
        await session.waitForInput()
        precondition(session.bar == .removeRoad && session.selection == nil && session.inspector.detail == nil)
        session.touch(plot, ended: true)
        await session.waitForInput()
        let budget = session.status!.budget
        session.removeSelected()
        session.removeSelected()
        await session.waitForInput()
        precondition(session.map!.snapshot.buildings.count == intact.buildings.count - 6)
        precondition(session.status!.budget == budget)
        precondition(session.map!.snapshot.roads == intact.roads && session.bar == .removeRoad)
        session.touch(Stroke(road, zoom: 1), ended: true)
        await session.waitForInput()
        precondition(session.removal != nil && session.selection == nil)
        session.removeSelectedRoad()
        await session.waitForInput()
        precondition(session.map!.snapshot.roads != intact.roads && session.bar == .removeRoad)
        session.undo()
        await session.waitForInput()
        precondition(session.map!.snapshot.roads == intact.roads)
        session.undo()
        await session.waitForInput()
        precondition(session.map!.snapshot.buildings.count == intact.buildings.count)
        session.touch(plot, ended: true)
        await session.waitForInput()
        precondition(session.selection != nil)
        session.redo()
        await session.waitForInput()
        precondition(session.selection == nil && session.map!.snapshot.buildings.count == intact.buildings.count - 6)
    }
}
