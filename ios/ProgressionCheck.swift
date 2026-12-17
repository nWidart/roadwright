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

        let bridge = game.previewStreet(
            startX: 130, startY: 400, x: 370, y: 400, reach: 12, shape: .straight)!
        precondition(game.buildStreet(id: bridge.id))
        precondition(game.progression().mapHint == "Route open · 0/6 arrived")
        _ = game.advance(steps: 60)
        precondition(game.progression().mapHint?.hasPrefix("Leaves ") == true)
        _ = game.advance(steps: 300)
        precondition(game.progression().mapHint == "Worker en route · 0/6 arrived")
        _ = game.advance(steps: 1441)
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
        precondition(session.visibleLevel == nil)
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
        precondition(session.visibleReward == mission.next)
        precondition(session.choices.compactMap(\.remaining).reduce(0, +) == mission.next.buildings)
        precondition(upgraded.mission?.unplaced == mission.next.buildings)
        precondition(upgraded.mission?.next.unlocks == ["Country road", "Expressway"])
        precondition(upgraded.mission?.flow == nil && upgraded.mission?.challenge?.done == false)
        precondition(session.visibleLevel == nil)
        session.reward = nil
        precondition(session.visibleLevel == 2)
        precondition(upgraded.mapHint?.hasSuffix("0/\(mission.next.buildings) placed") == true)
        var later = upgraded
        later.level = 3
        precondition(later.mapHint == nil)
        let step = upgraded.objective!.action
        guard case .place(let model) = step else { preconditionFailure("Expected a new building") }
        session.play(at: .fast)
        session.guide(step, on: session.map!)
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
    }
}
