import Foundation

@MainActor
func checkAdvancedRoads(_ session: Session) async throws {
    func stroke(_ x: CGFloat, _ y: CGFloat) -> Stroke {
        Stroke(CGPoint(x: x, y: y), zoom: 2)
    }
    func tap(_ x: CGFloat, _ y: CGFloat) {
        session.touch(stroke(x, y), ended: true)
    }
    let before = session.map!.snapshot.roads
    let money = session.status!.budget
    session.street(mode: .grid, block: 64)
    tap(70, 680)
    tap(262, 680)
    tap(262, 560)
    await session.waitForInput()
    precondition(session.notice?.contains("water") == true && session.grid.axis != nil)
    precondition(session.map!.snapshot.roads == before && session.status!.budget == money)
    session.clearStart()
    tap(470, 680)
    tap(478, 681)
    await session.waitForInput()
    precondition(session.grid.axis == nil && session.notice != nil)
    tap(660, 685)
    await session.waitForInput()
    precondition(session.grid.axis?.y == 680)
    let guide = session.grid.guide(block: 64)
    precondition(guide.count == 4 && guide.last == CGPoint(x: 662, y: 680))
    session.backRoad()
    await session.waitForInput()
    precondition(session.grid.origin != nil && session.grid.axis == nil)
    tap(662, 680)
    session.touch(stroke(662, 560), ended: false)
    await session.waitForInput()
    let plan = session.roadPlan!
    precondition(plan.allowed && plan.cost > 0 && plan.roads.count > 4, plan.note)
    session.cancelTouch()
    await session.waitForInput()
    precondition(session.grid.axis != nil && session.map!.snapshot.roads == before)
    tap(662, 560)
    await session.waitForInput()
    precondition(session.grid.origin == nil && session.saved && session.status!.budget == money - plan.cost)
    session.export(session.slots[0].id)
    await session.waitForInput()
    try session.document!.data.write(to: URL(fileURLWithPath: CommandLine.arguments[2] + ".grid.json"))
    session.undo()
    await session.waitForInput()
    precondition(session.map!.snapshot.roads == before)
    session.street()
    tap(470, 680)
    tap(750, 680)
    await session.waitForInput()
    let intact = session.map!.snapshot.roads
    precondition(Session.openRoadGroup(2, level: 1) == 0)
    precondition(Session.openRoadGroup(2, level: 5) == 2)
    precondition(Session.openRoadGroup(3, level: 1) == 3)
    let oneWay = Session.roads.first { $0.name == "One-way street" }!
    precondition(RoadMode.upgrade.confirmation == "Apply" && RoadMode.removeLane.confirmation == "Remove")
    precondition(RoadMode.smallBrush.confirmation == "Cut" && RoadMode.addLane.confirmation == "Build")
    for action in [InspectedRoadAction.addLane, .removeLane, .reshape, .upgrade(oneWay), .remove] {
        session.stopDrawing()
        session.inspect(.map(x: 540, y: 683, reach: 8))
        await session.waitForInput()
        let picked = session.inspector.detail!.frame.road!
        precondition(picked.name == "Street" && picked.forward == 1 && picked.backward == 1 && picked.speed == 30)
        session.editInspectedRoad(action)
        await session.waitForInput()
        precondition(session.inspector.detail == nil && !session.playing)
        switch action {
        case .addLane, .reshape:
            precondition(session.roadPin?.pickX == 540 && session.roadPin?.pickY == 683)
        case .upgrade:
            precondition(session.roadMode == .upgrade && session.pendingRoad != nil)
        case .removeLane:
            precondition(session.pendingRoad == nil && session.roadHint.contains("at least one lane"))
        case .remove:
            precondition(session.removal?.road == picked.road)
        }
        if action == .addLane {
            precondition(session.roadPin?.outward.last == 1)
            tap(650, 683)
            await session.waitForInput()
            precondition(session.pendingRoad != nil && session.map!.snapshot.roads == intact)
            session.confirmRoad()
            await session.waitForInput()
            precondition(session.saved && session.map!.snapshot.roads != intact)
            session.stopDrawing()
            session.inspect(.map(x: 590, y: 685, reach: 8))
            await session.waitForInput()
            session.editInspectedRoad(.removeLane)
            await session.waitForInput()
            precondition(session.roadMode == .removeLane && session.pendingRoad != nil, session.roadHint)
            session.backRoad()
            await session.waitForInput()
            precondition(session.pendingRoad == nil)
            session.undo()
            await session.waitForInput()
        }
        session.stopDrawing()
        await session.waitForInput()
        precondition(session.bar == .play && session.roadPin == nil && session.pendingRoad == nil)
        precondition(session.removal == nil && session.map!.snapshot.roads == intact)
    }
    for mode in [RoadMode.smallBrush, .largeBrush] {
        session.street(mode: mode)
        tap(600, 680)
        await session.waitForInput()
        precondition(session.pendingRoad != nil && session.map!.snapshot.roads == intact)
        session.cancelTouch()
        precondition(session.pendingRoad == nil)
        tap(600, 680)
        await session.waitForInput()
        session.confirmRoad()
        await session.waitForInput()
        precondition(session.map!.snapshot.roads != intact)
        session.undo()
        await session.waitForInput()
        precondition(session.map!.snapshot.roads == intact)
    }
    session.street(mode: .addBus)
    tap(540, 683)
    await session.waitForInput()
    precondition(session.roadPin != nil && session.roadPlan == nil)
    tap(650, 683)
    await session.waitForInput()
    precondition(session.pendingRoad != nil && session.map!.snapshot.roads == intact)
    session.confirmRoad()
    await session.waitForInput()
    precondition(session.roadPin == nil && session.saved)
    let paint = session.map!.snapshot.markings
    precondition(session.map!.lineKinds.contains(7))
    session.export(session.slots[0].id)
    await session.waitForInput()
    try session.document!.data.write(to: URL(fileURLWithPath: CommandLine.arguments[2] + ".lane.json"))
    session.street(mode: .paint)
    session.touch(stroke(600, 685), ended: false)
    await session.waitForInput()
    precondition(session.roadPlan!.allowed && session.roadPlan!.cost < 0)
    tap(600, 685)
    await session.waitForInput()
    precondition(session.map!.snapshot.markings != paint)
    session.undo()
    await session.waitForInput()
    precondition(session.map!.snapshot.markings == paint)
    session.undo()
    await session.waitForInput()
    session.street(mode: .addLane)
    var drag = stroke(540, 683)
    drag.move(CGPoint(x: 650, y: 683))
    session.touch(drag, ended: true)
    await session.waitForInput()
    precondition(session.pendingRoad != nil && session.map!.snapshot.roads == intact)
    session.confirmRoad()
    await session.waitForInput()
    precondition(session.saved && !session.canRedo && !session.map!.lineKinds.contains(7))
    let wide = session.map!.snapshot.roads
    session.street(mode: .removeLane)
    tap(600, 677)
    await session.waitForInput()
    precondition(session.pendingRoad == nil && session.roadRefused)
    tap(600, 685)
    await session.waitForInput()
    precondition(session.pendingRoad != nil && session.map!.snapshot.roads == wide)
    session.confirmRoad()
    await session.waitForInput()
    precondition(session.map!.snapshot.roads != wide)
    session.undo()
    await session.waitForInput()
    precondition(session.map!.snapshot.roads == wide)
    session.street(mode: .clearTraffic)
    tap(600, 680)
    await session.waitForInput()
    precondition(!session.brush.canClear && session.notice != nil)
    session.street()
    session.undo()
    await session.waitForInput()
    precondition(session.start == nil)
    session.undo()
    await session.waitForInput()
    precondition(session.start != nil && session.status!.budget == money && session.map!.snapshot.roads == before)
    session.stopDrawing()
}

@MainActor
func checkTrafficBrush(_ store: TownStore) async throws {
    let town = try store.create(.classic(.peak), name: "Traffic brush")
    for (x, y, a, b) in [(215, 480, 285, 480), (250, 480, 250, 290)] {
        let road = town.game.previewStreet(startX: Float(x), startY: Float(y), x: Float(a), y: Float(b),
                                           reach: 6, shape: .straight)!
        precondition(road.allowed && town.game.buildStreet(id: road.id))
    }
    let frame = town.game.advance(steps: 2100)
    precondition(frame.vehicles > 0)
    try store.save(town)
    let session = Session(store: store)
    session.load(.resume)
    await session.waitForInput()
    session.street(mode: .clearTraffic)
    let dab = Stroke(frame.positions.point(0), zoom: 2)
    session.touch(dab, ended: false)
    await session.waitForInput()
    precondition(!session.brush.vehicles.isEmpty && !session.brush.canClear)
    session.touch(dab, ended: true)
    await session.waitForInput()
    precondition(session.brush.canClear && session.status!.vehicles == frame.vehicles)
    session.backRoad()
    session.clearTraffic()
    await session.waitForInput()
    precondition(!session.brush.canClear && session.status!.vehicles == frame.vehicles)
    session.touch(dab, ended: true)
    await session.waitForInput()
    let selected = session.brush.vehicles.count / 2
    session.clearTraffic()
    await session.waitForInput()
    precondition(selected > 0 && session.status!.vehicles == frame.vehicles - UInt32(selected))
    precondition(session.saved && !session.canUndo && session.map!.snapshot.roads == town.game.map().roads)
    let reopened = try store.resume()!
    precondition(reopened.game.advance(steps: 0).vehicles == session.status!.vehicles)
}

private extension MapPaths {
    var lineKinds: Set<Float> {
        var kinds = Set<Float>()
        snapshot.markings.eachLine(2) { head, _ in kinds.insert(head[0]) }
        return kinds
    }
}
