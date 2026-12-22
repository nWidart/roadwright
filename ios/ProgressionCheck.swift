import Foundation

extension Check {
    @MainActor
    static func checkProgression(store: TownStore, river: Data) async throws {
        let town = try store.add(river)
        let game = town.game
        let opening = game.progression()
        precondition(opening.level == 1 && opening.scenario == "river")
        precondition(opening.lastDay == nil && opening.happiness == nil)
        precondition(opening.mapHint == "Bridge the river")
        let mission = opening.mission!
        precondition(mission.challenge?.tally == "0/6" && mission.flow == nil)
        precondition(mission.waiting.contains { $0.reason == "No route" && $0.count == mission.total })
        precondition(!mission.penalties.isEmpty && mission.satisfaction != nil)
        precondition(mission.next.unlocks.contains("Avenue") && mission.next.money > 0)

        await checkGoalNavigation(store: store)
        let bridge = game.previewStreet(
            startX: 130, startY: 400, x: 370, y: 400, reach: 12, shape: .straight)!
        precondition(game.buildStreet(id: bridge.id))
        precondition(game.progression().mapHint == "Route open · 0/6 arrived")
        _ = game.advance(steps: 60)
        precondition(game.progression().mapHint?.hasPrefix("Leaves ") == true)
        _ = game.advance(steps: 40)
        precondition(game.progression().mapHint == "Worker en route · 0/6 arrived")
        // Hamlet and the scenarios keep the older next step beside the card.
        let crossing = game.progression()
        precondition(!crossing.numbered && crossing.card!.guide.isEmpty && crossing.card!.heading == "0/6 arrived")
        precondition(crossing.card!.rows.follow != nil && !crossing.card!.otherRows.isEmpty)
        _ = game.advance(steps: 740)
        precondition(game.progression().mission?.challenge?.tally == "1/6")
        _ = game.advance(steps: 961)
        try store.save(town)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        let progress = await session.townProgress()!
        precondition(progress.budget == session.status?.budget && progress.people == session.status?.people)
        precondition(progress.happiness != nil && progress.mission?.flow != nil)
        precondition(progress.mission?.challenge?.tally == "3/6")
        precondition(session.visibleLevel == 1)
        precondition(progress.mapHint == "Worker en route · 3/6 arrived")
        var finished = progress
        finished.mission?.challenge?.done = true
        finished.mission?.completed = 8
        finished.objective?.hint = "Trip underway"
        precondition(finished.mapHint == "Trip underway · 8/9 buildings")
        session.toggleMenu()
        precondition(session.visibleLevel == 1)
        session.toggleMenu()
        let day = progress.lastDay!
        precondition(day.day == 1 && day.onTime == 3 && day.workers == 3)
        precondition(day.earned == 101 && day.upkeep == 5)
        precondition(session.reward == nil)

        // Cross the level boundary in normal playback without waiting for wall time.
        session.playing = true
        session.toggleMenu()
        await session.play { deadline in
            if session.status!.level > 1 || session.status!.tick > 6000 {
                session.playing = false
            }
            return deadline + .milliseconds(250)
        }
        let upgraded = await session.townProgress()!
        let window = session.reward!
        precondition(upgraded.level == 2 && window.kicker == "River crossing complete" && window.title == "City Level 2")
        precondition(window.money == "+$\(mission.next.money.formatted())" && !window.expand.isEmpty)
        precondition(window.secondTown.isEmpty && window.goals.hasPrefix("Level 2 goals"))
        precondition(window.buildings.map(\.count).reduce(0, +) == mission.next.buildings && window.pickTools)
        precondition(session.visibleReward == nil)
        session.toggleMenu()
        precondition(session.visibleReward == window && session.daily == nil)
        // The window holds the clock until the player closes it.
        session.playing = true
        precondition(!session.playing)
        precondition(session.choices.compactMap(\.remaining).reduce(0, +) == mission.next.buildings)
        precondition(upgraded.mission?.unplaced == mission.next.buildings)
        precondition(upgraded.mission?.next.unlocks == ["Country road", "Expressway"])
        precondition(upgraded.mission?.flow == nil)
        // The shifts of yesterday count at once, as on the web.
        let shifts = upgraded.mission!.challenge!
        precondition(shifts.done && shifts.tally == "3/3 yesterday", shifts.tally)
        precondition(session.visibleLevel == nil)
        session.reward = nil
        precondition(session.playing && session.visibleLevel == 2)
        for unlock in window.unlocks {
            session.reward = window
            session.reward = nil
            session.use(unlock.tool)
            precondition(!session.playing)
            precondition(session.drawing && (session.road.name == unlock.name || session.layoutChoice?.name == unlock.name))
            session.stopDrawing()
            await session.waitForInput()
            precondition(session.playing)
        }
        session.playing = false
        precondition(upgraded.mapHint?.hasSuffix("0/\(mission.next.buildings) placed") == true)
        var later = upgraded
        later.level = 3
        precondition(later.mapHint == upgraded.mapHint)
        later.mission = nil
        precondition(later.mapHint == nil)
        let step = upgraded.objective!.action
        guard case .place(let model) = step else { preconditionFailure("Expected a new building") }
        session.play(at: .fast)
        let selected = await session.follow(.step(step: step), on: session.map!)
        precondition(selected)
        precondition(session.buildingTool == .place(model) && session.visibleLevel == nil)
        session.stopDrawing()
        precondition(session.playing)
        session.toggleMenu()
        session.setFreeBuild(true)
        await session.waitForInput()
        precondition(session.status?.freeBuild == true && session.playing)
        session.setFreeBuild(false)
        await session.waitForInput()
        precondition(session.status?.freeBuild == false && session.playing)
        // The level award must reach the map even when no buildings changed.
        let survey = session.map!
        precondition(survey.snapshot.tiles[5] == 1 && survey.snapshot.unlockable.count == 16)
        let budget = session.status!.budget
        session.unlockTile(x: -1, y: 1, in: survey)
        session.unlockTile(x: 0, y: 1, in: survey)
        await session.waitForInput()
        precondition(session.saved && session.error == nil && session.status!.budget == budget)
        precondition(session.map!.snapshot.tiles[5] == 0 && session.map!.snapshot.unlocked == [0, 0, -1, 1])
        let expanded = try store.resume()!
        precondition(expanded.game.map().unlocked == [0, 0, -1, 1])
        session.load(.resume)
        await session.waitForInput()
        precondition(session.status?.level == 2 && session.reward == nil)
        precondition(session.map!.snapshot.unlocked == [0, 0, -1, 1])
        try await checkCommuterGoal(store: store)
    }

    @MainActor
    private static func checkCommuterGoal(store: TownStore) async throws {
        let town = try Town(start: .classic(.hamlet), name: "Two blocks")
        let game = town.game
        for (x, y): (Float, Float) in [(210, 500), (560, 500), (380, 640)] {
            let street = game.previewStreet(startX: 380, startY: 500, x: x, y: y, reach: 6, shape: .straight)!
            precondition(game.buildStreet(id: street.id))
        }
        precondition(game.buildingSite(x: 290, y: 520, model: 0, source: nil, commit: true).allowed)
        precondition(game.progression().objective?.action == .place(model: 3))
        precondition(game.buildingSite(x: 515, y: 520, model: 3, source: nil, commit: true).allowed)
        for _ in 0..<180 {
            _ = game.advance(steps: 10)
            if game.progression().card!.rows.worker != nil { break }
        }
        let session = Session(store: store)
        session.load(.restore(try town.export()))
        await session.waitForInput()
        let map = session.map!
        let rows = await session.townProgress()!.card!.rows
        let people = rows.compactMap(\.step).first { if case .people = $0 { true } else { false } }!
        let inspected = await session.follow(people, on: map)
        await session.waitForInput()
        precondition(inspected && session.inspector.expanded && session.inspector.people)
        session.dismissInspection()
        let opened = await session.follow(rows.worker!, on: map, compactHeight: true)
        precondition(opened && session.inspector.expanded)
        let point = session.inspector.detail!.position(in: session.status!, blend: 1)!
        let camera = session.camera!
        precondition((camera.x - point.x) * camera.zoom >= 100 && camera.y == point.y)
        _ = game.advance(steps: 3600)
        let after = game.progression()
        precondition(after.mission?.challenge?.done == true)
    }

    @MainActor
    private static func checkGoalNavigation(store: TownStore) async {
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        let map = session.map!
        let card = await session.townProgress()!.card!
        let steps = (card.rows + card.otherRows).compactMap(\.step)
        let building = steps.first { if case .step(.inspect) = $0 { true } else { false } }!

        session.play(at: .fast)
        session.toggleMenu()
        let opened = await session.follow(building, on: map)
        precondition(opened && session.bar == .play && session.playing)
        await session.waitForInput()
        let report = session.inspector.detail!.building!
        precondition(session.inspector.expanded && !session.inspector.people && !report.hasTrip)
        let camera = session.camera!
        precondition(camera.x == report.at.x && (camera.y - report.at.y) * camera.zoom >= 120)
        session.dismissInspection()
        await session.waitForInput()
        // An empty deck has nothing to place.
        let empty = await session.follow(.step(step: .place(model: 0)), on: map)
        precondition(!empty && session.bar == .play)

        session.load(.resume)
        await session.waitForInput()
        let replaced = await session.follow(building, on: map)
        precondition(!replaced && session.inspector.request == nil)

        precondition(session.showCongestion(on: session.map!))
        await session.waitForInput()
        precondition(session.overlay?.layer == .congestion && session.visibleLevel == 1)
        precondition(!session.showCongestion(on: map))
        precondition(session.guide(.logistics, on: session.map!))
        await session.waitForInput()
        precondition(session.overlay?.layer == .logistics && session.visibleLevel == 1)
    }
}

extension GoalRow {
    var step: GuideStep? {
        switch self {
        case .goal(_, _, _, _, let step), .part(_, _, let step, _): step
        case .button(let action): action.step
        case .note: nil
        }
    }
}

extension Array where Element == GoalRow {
    var follow: GuideStep? { compactMap(\.step).first { if case .follow = $0 { true } else { false } } }
    // The first goal of Hamlet opens the resident who has to cross two blocks.
    var worker: GuideStep? {
        compactMap(\.step).first {
            switch $0 {
            case .follow, .step(.resident): true
            default: false
            }
        }
    }
}
