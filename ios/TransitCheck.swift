import Foundation

private func busLine(_ id: Int, _ name: String, loads: [Int], waiting: Int, paused: Bool = false,
                     end: String = "[9,30]") throws -> BusLine {
    let buses = loads.map { #"{"load":\#($0),"pos":[0,0]}"# }.joined(separator: ",")
    let json = #"{"id":\#(id),"name":"\#(name)","paused":\#(paused),"broken":false,"stops":[[0,0],\#(end)],"buses":[\#(buses)],"#
        + #""waiting":[0,\#(waiting)],"seats":12,"boarded":0,"completed":0,"missed":0,"periods":[],"interval":10}"#
    return try JSONDecoder().decode(BusLine.self, from: Data(json.utf8))
}

func checkBusList() throws {
    let lines = try [
        busLine(1, "Line 10", loads: [2], waiting: 5),
        busLine(2, "Line 2", loads: [1, 4], waiting: 0),
        busLine(3, "Airport", loads: [0, 0, 0], waiting: 5, paused: true),
    ]
    func order(_ sort: BusSort, _ reversed: Bool = false) -> [UInt32] {
        sort.order(lines, reversed: reversed).map(\.id)
    }
    precondition(order(.number) == [1, 2, 3] && order(.number, true) == [3, 2, 1])
    precondition(order(.name) == [3, 2, 1] && order(.name, true) == [1, 2, 3])
    // A paused line has no buses on the road, and equal lines keep their order.
    precondition(order(.fleet) == [2, 1, 3] && order(.fleet, true) == [3, 1, 2])
    precondition(order(.aboard) == [2, 1, 3])
    precondition(order(.waiting) == [1, 3, 2] && order(.waiting, true) == [2, 1, 3])
    var transit = Transit()
    transit.lines = lines
    precondition(transit.frame(lines[0]) == CGRect(x: 0, y: 0, width: 9, height: 30))
    // A line on its own hides the stops of the others, but no free stop.
    transit.lines = try [lines[0], busLine(4, "Far", loads: [], waiting: 0, end: "[50,50]")]
    transit.stops = [(0, 0), (9, 30), (50, 50), (70, 70)].enumerated().map {
        BusStop(id: UInt32($0), name: "", pos: CGPoint(x: $1.0, y: $1.1))
    }
    transit.focus = lines[0].id
    precondition(!transit.alone && transit.visibleStops.count == 4)
    transit.solo = true
    precondition(transit.alone && transit.visibleStops.map(\.id) == [0, 1, 3])
    transit.lines = [lines[0]]
    precondition(!transit.alone)
    precondition(busClock(1439.6) == "00:00" && busClock(65) == "01:05")
}

func checkTransit(input: String, output: String) throws {
    try checkBusList()
    let town = try Town(id: UUID(), data: Data(contentsOf: URL(fileURLWithPath: input + ".shuttle")))
    let game = town.game
    var buses = Transit()
    try buses.refresh(game)
    let line = buses.lines[0]
    // The list is there before any route is planned. The lines wait their turn.
    precondition(buses.pending == [line.id] && buses.paths.isEmpty && buses.notes.isEmpty)
    buses.receive(try BusLineRoute(line.id, game))
    precondition(buses.pending.isEmpty && buses.notes.count == 1)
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
    precondition(draft.peak == 2)
    let plan = try draft.plan(game)
    precondition(plan.problem == nil && plan.paths.count == 4)
    let projections = [0, plan.times.last!].map { draft.departures(plan, offset: $0) }
    try JSONEncoder().encode(projections).write(to: URL(fileURLWithPath: output + ".trips"))
    let names = ["First", "Middle", "Last"]
    let out = BusTrips(draft, plan, names: names, returning: false)
    let back = BusTrips(draft, plan, names: names, returning: true)
    precondition(out.stops == names && back.stops == names.reversed())
    precondition(out.times.count == projections[0].count && back.times.count == projections[1].count)
    precondition(out.times[0][0] == "06:00" && back.times[0][0] == busClock(projections[1][0]))
    precondition(out.times.allSatisfy { $0.count == 3 } && back.times.allSatisfy { $0.count == 3 })
    var rush = draft
    rush.periods = [[6, 2], [12, 2], [19, 2]]
    var demand = Array(repeating: 0, count: 24)
    demand[2] = 8
    rush.matchDemand(demand, seconds: 100)
    precondition(rush.periods == [[6, 1], [12, 1], [19, 2]])
    rush.divide(into: 4)
    precondition(rush.periods == [[6, 1], [10, 1], [16, 1], [20, 2]] && rush.fleet == 2)
    rush.divide(into: 0)
    precondition(rush.periods.isEmpty && rush.fleet == 2)
    func save() throws {
        let saved = try buses.apply(.save, game: game)
        precondition(saved && buses.draft == nil)
    }
    buses.draft = draft
    try save()
    precondition(buses.focus == line.id)
    precondition(buses.lines[0].periods == draft.periods)
    precondition(buses.stops.count == 3)
    try buses.details(.stop(buses.stops[0].id), game)
    precondition(buses.board != nil)
    try buses.details(.line(line.id), game)
    precondition(buses.notes[line.id]!.times.count == 3 && buses.notes[line.id]!.offDuty.count == buses.lines[0].buses.count)
    // While the clock runs, an open line plans its route once a second at most.
    buses.notes.removeAll()
    let now = ContinuousClock.now
    try buses.details(.line(line.id), game, live: true, at: now)
    precondition(buses.notes.isEmpty)
    try buses.details(.line(line.id), game, live: true, at: now + .seconds(1))
    precondition(buses.notes.count == 1)
    buses.notes.removeAll()
    try buses.details(.line(line.id), game, live: true, at: now + .milliseconds(1900))
    precondition(buses.notes.isEmpty)
    try buses.details(.report(line.id), game)
    precondition(buses.report!.days.last!.figures.count == 6)

    // What the player saw stays while new words are on their way.
    try buses.details(.line(line.id), game)
    buses = Transit(reopening: buses)
    _ = try buses.apply(.open, game: game)
    precondition(buses.page == .manager && buses.pending == [line.id])
    precondition(buses.notes.count == 1 && buses.paths[line.id]?.count == 4 && buses.stopNotes.count == 3)

    // A copy takes the stops and the schedule, but not the name.
    _ = try buses.apply(.draft(line: line.id, copy: true, stop: nil, page: nil), game: game)
    let copy = buses.draft!
    precondition(copy.id == 0 && copy.stops == buses.lines[0].stops && copy.periods == draft.periods)
    precondition(!copy.name.isEmpty && copy.name != line.name && copy.colour != line.colour)
    precondition(buses.quote!.stops.count == 3 && buses.schedule!.periods.count == 3)
    // A new name and colour do not touch the service.
    _ = try buses.apply(.draft(line: line.id, copy: false, stop: nil, page: .service), game: game)
    precondition(buses.page == .service)
    buses.draft!.name = "Hill shuttle"
    buses.draft!.colour = 5
    try save()
    precondition(buses.lines[0].name == "Hill shuttle" && buses.lines[0].colour == 5)
    precondition(buses.lines[0].periods == draft.periods)
    buses.draft = BusDraft(buses.lines[0])
    buses.draft!.name = line.name
    buses.draft!.colour = line.tint
    try save()
    try town.export().write(to: URL(fileURLWithPath: output + ".shuttle"))
}

@MainActor
private extension Session {
    func send(_ request: Transit.Request) async {
        buses(request)
        await waitForInput()
    }

    // Lets the clock run, and stops it again.
    func run(_ ticks: UInt64) async {
        let end = status!.tick + ticks
        playing = true
        await play { deadline in
            if self.status!.tick >= end { self.playing = false }
            return deadline
        }
    }
}

@MainActor
func checkBusSession(store: TownStore, input: Data) async throws {
    let slot = try store.add(input)
    let session = Session(store: store)
    session.load(.slot(slot.id))
    await session.waitForInput()
    session.play(at: .fast)
    await session.send(.open)
    precondition(session.transit.page == .manager && session.playing)
    session.transit.placing = true
    precondition(!session.playing)
    await session.send(.open)
    precondition(session.playing)
    session.playing = false
    session.startLine()
    await session.waitForInput()
    await session.send(.open)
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
    let fleet = session.transit.draft!.fleet
    precondition(session.transit.draft!.name == "Line 1" && fleet > 0)
    session.transit.draft!.fleet = 6
    session.reviewBusDraft()
    await session.waitForInput()
    precondition(session.transit.quote!.short && !session.transit.quote!.canSave)
    await session.send(.save)
    precondition(session.transit.problem != nil && session.status?.budget == cash)
    precondition(session.transit.stops.isEmpty && session.transit.draft != nil)
    session.transit.draft!.fleet = fleet
    await session.send(.save)
    precondition(session.status!.budget == cash - 1600 && session.saved)
    precondition(session.transit.lines.count == 1 && session.transit.draft == nil)
    let reopened = try store.open(slot.id)
    var saved = Transit()
    try saved.refresh(reopened.game)
    precondition(saved.stops.count == 2 && saved.lines.count == 1)
    await session.send(.tap(Stroke(CGPoint(x: 130, y: 360), zoom: 1)))
    precondition(session.transit.board!.arrivals.first?.line == 1)
    precondition(session.playing && session.speed == .fast)
    await session.send(.inspect(.line(1)))
    precondition(session.playing && session.transit.page == .line(1))
    // The same page opens from the line on the map, a finger beside it.
    session.transit = Transit(reopening: session.transit)
    await session.send(.open)
    await session.send(.tap(Stroke(CGPoint(x: 140, y: 410), zoom: 1)))
    precondition(session.transit.page == .line(1) && session.transit.focus == 1)
    session.transit.page = nil
    await session.send(.tap(Stroke(CGPoint(x: 700, y: 410), zoom: 1)))
    precondition(session.transit.page == nil && session.transit.focus == nil)
    // The statistics lead to the days of a line, also from another tool.
    session.stopDrawing()
    await session.send(.performance)
    precondition(session.bar == .buses && session.transit.page == .report(1) && session.transit.report != nil)
    await session.send(.inspect(.stop(session.transit.stops[0].id)))
    await session.play { deadline in
        if session.status!.tick >= 10 { session.playing = false }
        return deadline
    }
    session.showLayer(.usage)
    await session.waitForInput()
    precondition(session.overlay!.groups.contains(1))
    session.play(at: .fast)
    let afterDispatch = session.status!.budget
    await session.send(.change(.pause(id: 1, paused: true)))
    precondition(session.playing && session.transit.budget?.available == 2)
    precondition(session.overlay!.groups.allSatisfy { $0 == 0 })
    await session.send(.change(.pause(id: 1, paused: false)))
    precondition(session.status!.budget == afterDispatch)

    // Pause on the page of a stop keeps the page and saves the town.
    let shown = session.transit.stops[0]
    await session.send(.inspect(.stop(shown.id)))
    await session.run(10)
    session.playing = true
    precondition(!session.saved)
    session.togglePlayback()
    await session.waitForInput()
    precondition(!session.playing && session.saved && session.transit.page == .stop(shown.id))
    session.togglePlayback()
    precondition(session.playing)

    try await checkQuestions(session)
    try await checkSchedule(session)
    try await checkLinesOneByOne(session)
    session.stopDrawing()
    precondition(session.bar == .play && session.transit.lines.isEmpty && session.playing)
}

// A question stands on its own. The page may renew or change under it.
@MainActor
private func checkQuestions(_ session: Session) async throws {
    func answer(words: String, confirm: String) async {
        // The clock renews the page, and then another page opens.
        await session.run(20)
        await session.send(.inspect(.manager))
        precondition(session.transit.question?.words == words && session.transit.question?.confirm == confirm)
        session.answerBusQuestion()
        precondition(session.transit.question == nil)
        await session.waitForInput()
        precondition(session.transit.problem == nil)
    }
    func line() async -> (BusLine, BusLineNotes) {
        await session.send(.inspect(.line(1)))
        return (session.transit.line(1)!, session.transit.notes[1]!)
    }
    var (one, notes) = await line()
    precondition(!notes.pauseQuestion.isEmpty)
    session.pauseLine(one, notes)
    await answer(words: notes.pauseQuestion, confirm: "Confirm pause")
    precondition(session.transit.line(1)!.paused)
    // Its buses are still there, so it resumes without a question.
    (one, notes) = await line()
    session.pauseLine(one, notes)
    precondition(session.transit.question == nil)
    await session.waitForInput()
    precondition(!session.transit.line(1)!.paused)

    // Another line takes a bus, so now it has to buy one.
    await session.send(.change(.pause(id: 1, paused: true)))
    session.editLine(session.transit.line(1)!, copy: true, page: .service)
    await session.waitForInput()
    session.transit.draft!.fleet = 1
    await session.send(.save)
    let copy = session.transit.lines.last!
    (one, notes) = await line()
    precondition(copy.id != 1 && !notes.resumeQuestion.isEmpty)
    session.pauseLine(one, notes)
    await answer(words: notes.resumeQuestion, confirm: "Confirm purchase")
    precondition(!session.transit.line(1)!.paused)
    await session.send(.inspect(.line(copy.id)))
    let last = session.transit.notes[copy.id]!
    session.transit.question = .delete(copy, last)
    await answer(words: last.deleteQuestion, confirm: "Confirm deletion")
    precondition(session.transit.lines.map(\.id) == [1])

    let stops = session.transit.stops.count
    await session.send(.change(.place(x: 130, y: 410)))
    precondition(session.transit.stops.count == stops + 1)
    session.transit.question = .remove(session.transit.stops.last!)
    await answer(words: "Remove this stop?", confirm: "Remove stop")
    precondition(session.transit.stops.count == stops)
    session.playing = true
}

// Back and a swipe leave the schedule in the same way.
@MainActor
private func checkSchedule(_ session: Session) async throws {
    func open() async {
        session.editLine(session.transit.line(1)!, page: .schedule)
        await session.waitForInput()
        precondition(session.transit.page == .schedule && session.transit.draft?.id == 1 && !session.playing)
    }
    let fleet = session.transit.line(1)!.buses.count
    for leave in [session.leaveBusPage, session.closeBusSheet] {
        await open()
        leave()
        await session.waitForInput()
        precondition(session.transit.page == .line(1) && session.transit.draft == nil && session.playing)
        // With a change, the player decides first.
        await open()
        session.transit.draft!.periods = [[6, 1], [16, 1], [20, 0]]
        leave()
        await session.waitForInput()
        precondition(session.transit.leaving && (session.transit.page == .schedule || session.transit.page == nil))
        session.keepSchedule()
        precondition(session.transit.page == .schedule && !session.transit.leaving)
        precondition(session.transit.draft?.periods.count == 3 && !session.playing)
        session.leaveSchedule()
        await session.waitForInput()
        precondition(session.transit.page == .line(1) && session.transit.draft == nil && !session.transit.leaving)
        precondition(session.playing && session.transit.line(1)!.periods.isEmpty)
        precondition(session.transit.line(1)!.buses.count == fleet)
    }
    // A draft of a route stays when its sheet closes, as the map shows it.
    session.editLine(session.transit.line(1)!, page: .service)
    await session.waitForInput()
    session.closeBusSheet()
    precondition(session.transit.page == nil && session.transit.draft?.id == 1)
    await session.send(.open)

    // No bus all day is no service, which cannot be saved.
    await open()
    session.transit.draft!.setBuses(0, in: 0)
    session.reviewBusDraft()
    await session.waitForInput()
    precondition(!session.transit.quote!.noService.isEmpty && !session.transit.quote!.canSave)
    session.leaveSchedule()
    await session.waitForInput()

    // The schedule of a paused line says when its buses come, also for free.
    await session.send(.change(.pause(id: 1, paused: true)))
    await open()
    precondition(session.transit.fleetNote == "Fleet assigned on resume")
    session.leaveSchedule()
    await session.waitForInput()
    session.stopDrawing()
    session.setFreeBuild(true)
    await session.send(.open)
    await open()
    precondition(session.transit.fleetNote == "Fleet assigned on resume")
    session.leaveSchedule()
    await session.waitForInput()
    await session.send(.change(.pause(id: 1, paused: false)))
    session.playing = true
}

// The list plans one route at a time, and one line stays alone on the map.
@MainActor
private func checkLinesOneByOne(_ session: Session) async throws {
    for _ in 0..<2 {
        session.editLine(session.transit.line(1)!, copy: true, page: .service)
        await session.waitForInput()
        await session.send(.save)
    }
    precondition(session.transit.lines.count == 3)
    session.transit.solo = true
    session.buses(.open)
    var turns = 0
    while session.transit.busy || !session.transit.pending.isEmpty {
        await session.waitForInput()
        turns += 1
    }
    precondition(turns >= 3 && session.transit.notes.count == 3)
    // Another line, a draft that is dropped and Undo keep it.
    precondition(session.transit.solo)
    session.startLine()
    await session.waitForInput()
    await session.send(.open)
    precondition(session.transit.solo)
    session.stopDrawing()
    session.street()
    for x in [130.0, 370] {
        session.touch(Stroke(CGPoint(x: x, y: 400), zoom: 1), ended: true)
        await session.waitForInput()
    }
    precondition(session.canUndo)
    session.stopDrawing()
    await session.send(.open)
    session.transit.solo = true
    for replay in [session.undo, session.redo] {
        replay()
        await session.waitForInput()
        await session.waitForInput()
        precondition(session.transit.page == .manager && session.transit.solo)
    }
    for id in [UInt32(3), 2] {
        await session.send(.inspect(.line(id)))
        session.transit.question = .delete(session.transit.line(id)!, session.transit.notes[id]!)
        session.answerBusQuestion()
        await session.waitForInput()
        precondition(session.transit.notes[id] == nil)
    }
    // It ends with the last pair of lines, and stays off for a new one.
    precondition(session.transit.lines.count == 1 && !session.transit.solo)
    session.playing = true
}
