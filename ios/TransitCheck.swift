import Foundation

func checkTransit(input: String, output: String) throws {
    let town = try Town(id: UUID(), data: Data(contentsOf: URL(fileURLWithPath: input + ".shuttle")))
    let game = town.game
    var buses = Transit()
    try buses.refresh(game)
    let line = buses.lines[0]
    precondition(line.name == "River shuttle" && line.colour == 3)
    precondition(buses.paths[line.id]?.count == 2 && buses.stops.count == 2)
    var draft = BusDraft(line)
    let original = draft.stops
    draft.insertAt = 1
    draft.add(CGPoint(x: 130, y: 410))
    precondition(draft.stops[1].y == 410 && draft.stops.last == original.last)
    draft.undo()
    precondition(draft.stops == original && draft.canRedo)
    draft.redo()
    precondition(draft.stops[1].y == 410 && !draft.canRedo)
    draft.undo()
    draft.remove(0)
    precondition(!draft.canRedo)
    draft.undo()
    draft.redo()
    precondition(draft.stops == Array(original.dropFirst()))
    draft.undo()
    draft.add(CGPoint(x: 130, y: 500))
    precondition(!draft.canRedo)
    draft.periods = [[0,0],[6,2],[19,1]]
    precondition(draft.peak == 2 && draft.daily(60) == 77.5)
    let plan = try draft.plan(game)
    precondition(plan.problem == nil && plan.paths.count == 4)
    let projections = [0, plan.times.last!].map { draft.departures(plan, offset: $0) }
    try JSONEncoder().encode(projections).write(to: URL(fileURLWithPath: output + ".trips"))
    var rush = draft
    rush.periods = [[6, 2], [12, 2], [19, 2]]
    var demand = Array(repeating: 0, count: 24)
    demand[2] = 8
    rush.matchDemand(demand, seconds: 100)
    precondition(rush.periods == [[6, 1], [12, 1], [19, 2]])
    precondition(game.changeBus(edit: draft.service).problem.isEmpty)
    try buses.refresh(game)
    precondition(buses.lines[0].periods == draft.periods)
    precondition(buses.stops.count == 3)
    try buses.details(.stop(buses.stops[0].id), game)
    try buses.details(.line(line.id), game)
    precondition(!buses.history.isEmpty)
    try town.export().write(to: URL(fileURLWithPath: output + ".shuttle"))
}

@MainActor
func checkBusSession(store: TownStore, input: Data) async throws {
    let slot = try store.add(input)
    let session = Session(store: store)
    session.load(.slot(slot.id))
    await session.waitForInput()
    session.play(at: .fast)
    session.buses(.open)
    await session.waitForInput()
    precondition(session.transit.page == .manager && session.playing)
    session.transit.placing = true
    precondition(!session.playing)
    session.buses(.open)
    await session.waitForInput()
    precondition(session.playing)
    session.playing = false
    session.startLine()
    await session.waitForInput()
    session.buses(.open)
    await session.waitForInput()
    precondition(!session.playing && session.transit.page == .manager)
    session.play(at: .fast)
    let cash = session.status!.budget
    session.startLine()
    await session.waitForInput()
    precondition(!session.playing)
    func tap(_ y: Double) async {
        session.touch(Stroke(CGPoint(x: 130, y: y), zoom: 1), ended: true)
        await session.waitForInput()
    }
    await tap(360)
    await tap(370)
    precondition(session.transit.problem != nil && session.transit.draft?.stops.count == 1)
    await tap(460)
    precondition(session.transit.plan?.paths.count == 2 && session.transit.stops.isEmpty)
    var draft = session.transit.draft!
    draft.fleet = 6
    session.buses(.change(draft.service))
    await session.waitForInput()
    precondition(session.transit.problem != nil && session.status?.budget == cash)
    precondition(session.transit.stops.isEmpty && session.transit.draft != nil)
    session.buses(.change(session.transit.draft!.service))
    await session.waitForInput()
    precondition(session.status!.budget == cash - 800 && session.saved)
    precondition(session.transit.lines.count == 1 && session.transit.draft == nil)
    let reopened = try store.open(slot.id)
    var saved = Transit()
    try saved.refresh(reopened.game)
    precondition(saved.stops.count == 2 && saved.lines.count == 1)
    session.buses(.tap(Stroke(CGPoint(x: 130, y: 360), zoom: 1)))
    await session.waitForInput()
    precondition(session.transit.arrivals.first?.line == 1)
    precondition(session.playing && session.speed == .fast)
    session.buses(.inspect(.line(1)))
    await session.waitForInput()
    precondition(session.playing && session.transit.page == .line(1))
    session.buses(.inspect(.stop(session.transit.stops[0].id)))
    await session.waitForInput()
    await session.play { deadline in
        if session.status!.tick >= 10 { session.playing = false }
        return deadline
    }
    session.showLayer(.usage)
    await session.waitForInput()
    precondition(session.overlay!.groups.contains(1))
    session.play(at: .fast)
    let afterDispatch = session.status!.budget
    session.buses(.change(.pause(id: 1, paused: true)))
    await session.waitForInput()
    precondition(session.playing && session.transit.budget?.available == 1)
    precondition(session.overlay!.groups.allSatisfy { $0 == 0 })
    session.buses(.change(.pause(id: 1, paused: false)))
    await session.waitForInput()
    precondition(session.status!.budget == afterDispatch)
    session.stopDrawing()
    precondition(session.bar == .play && session.transit.lines.isEmpty && session.playing)
}
