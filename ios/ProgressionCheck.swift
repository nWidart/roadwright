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
        precondition(game.progression().step(for: .challenge) != nil)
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
        precondition(upgraded.level == 2 && session.reward == mission.next)
        precondition(session.visibleReward == nil)
        session.toggleMenu()
        precondition(session.visibleReward == mission.next && session.daily == nil)
        precondition(session.choices.compactMap(\.remaining).reduce(0, +) == mission.next.buildings)
        precondition(upgraded.mission?.unplaced == mission.next.buildings)
        precondition(upgraded.mission?.next.unlocks == ["Country road", "Expressway"])
        precondition(upgraded.mission?.flow == nil)
        // The shifts of yesterday count at once, as on the web.
        let shifts = upgraded.mission!.challenge!
        precondition(shifts.done && shifts.tally == "3/3 yesterday", shifts.tally)
        precondition(session.visibleLevel == nil)
        session.reward = nil
        precondition(session.visibleLevel == 2)
        precondition(upgraded.mapHint?.hasSuffix("0/\(mission.next.buildings) placed") == true)
        var later = upgraded
        later.level = 3
        precondition(later.mapHint == upgraded.mapHint)
        later.mission = nil
        precondition(later.mapHint == nil)
        let step = upgraded.objective!.action
        guard case .place(let model) = step else { preconditionFailure("Expected a new building") }
        session.play(at: .fast)
        precondition(upgraded.step(for: .placement) == step)
        let selected = await session.guide(.placement, level: upgraded.level, on: session.map!)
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
        precondition(game.progression().step(for: .placement) == .place(model: 3))
        precondition(game.buildingSite(x: 515, y: 520, model: 3, source: nil, commit: true).allowed)
        for _ in 0..<180 {
            _ = game.advance(steps: 10)
            if game.progression().step(for: .challenge) != nil { break }
        }
        let session = Session(store: store)
        session.load(.restore(try town.export()))
        await session.waitForInput()
        let map = session.map!
        let waiting = await session.townProgress()!.mission!.waiting
        let people = waiting.first { MissionGoal.waiting($0.reason).showPeople }!
        let inspected = await session.guide(.waiting(people.reason), level: 1, on: map)
        await session.waitForInput()
        precondition(inspected && session.inspector.expanded && session.inspector.people)
        session.dismissInspection()
        let opened = await session.guide(.challenge, level: 1, on: map, compactHeight: true)
        precondition(opened && session.inspector.expanded)
        let point = session.inspector.detail!.position(in: session.status!, blend: 1)!
        let camera = session.camera!
        precondition((camera.x - point.x) * camera.zoom >= 100 && camera.y == point.y)
        _ = game.advance(steps: 3600)
        let after = game.progression()
        precondition(after.mission?.challenge?.done == true && after.step(for: .challenge) == nil)
    }

    @MainActor
    private static func checkGoalNavigation(store: TownStore) async {
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        let map = session.map!
        var town = await session.townProgress()!
        let mission = town.mission!
        precondition(town.step(for: .placement) == nil && town.step(for: .challenge) == nil)
        precondition(town.step(for: .trips) == town.step(for: .waiting("No route")))
        precondition(town.step(for: .satisfaction) == mission.penalties.first?.action)
        precondition(town.step(for: .penalty(mission.penalties[0].reason)) != nil)

        session.play(at: .fast)
        session.toggleMenu()
        let opened = await session.guide(.waiting("No route"), level: town.level, on: map)
        precondition(opened && session.bar == .play && session.playing)
        await session.waitForInput()
        let building = session.inspector.detail!.building!
        precondition(session.inspector.expanded && !session.inspector.people && !building.hasTrip)
        let camera = session.camera!
        precondition(camera.x == building.at.x && (camera.y - building.at.y) * camera.zoom >= 120)
        session.toggleMenu()
        let gone = await session.guide(.waiting("Trip underway"), level: town.level, on: map)
        let stale = await session.guide(.trips, level: town.level + 1, on: map)
        precondition(!gone && !stale && session.bar == .menu && session.inspector.request == nil)

        session.load(.resume)
        await session.waitForInput()
        let replaced = await session.guide(.trips, level: town.level, on: map)
        precondition(!replaced && session.inspector.request == nil)

        town.delays = [JunctionDelay(x: 4, y: 7, level: 0, lost: 160)]
        precondition(!town.trafficBlocked && town.step(for: .flow) == nil)
        town.mission?.flow = mission.targetFlow - 0.01
        precondition(town.trafficBlocked && town.step(for: .flow) == .locate(x: 4, y: 7))
        town.mission?.flow = mission.targetFlow
        town.mission?.satisfaction = mission.targetSatisfaction
        precondition(town.step(for: .flow) == nil && town.step(for: .satisfaction) == nil)
        precondition(town.step(for: .penalty(mission.penalties[0].reason)) != nil)
        precondition(!town.trafficBlocked)
        var delayGoal = town
        delayGoal.level = 4
        delayGoal.mission?.challenge?.done = false
        precondition(delayGoal.trafficBlocked)
        delayGoal.mission?.challenge?.done = true
        precondition(!delayGoal.trafficBlocked)
        town.delays = []
        town.mission?.flow = 0
        precondition(town.step(for: .flow) == nil)

        precondition(session.showCongestion(on: session.map!))
        await session.waitForInput()
        precondition(session.overlay?.layer == .congestion && session.visibleLevel == town.level)
        precondition(!session.showCongestion(on: map))
        precondition(session.guide(.logistics, on: session.map!))
        await session.waitForInput()
        precondition(session.overlay?.layer == .logistics && session.visibleLevel == town.level)
    }
}
