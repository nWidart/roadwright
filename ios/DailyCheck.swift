import Foundation

extension Check {
    @MainActor
    static func checkDaily(store: TownStore, river: Data) async throws {
        let town = try store.add(river)
        _ = town.game.advance(steps: 1798)
        try store.save(town)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        precondition(session.daily == nil)
        session.play(at: .fastest)
        await session.play { deadline in
            if session.status!.tick > 1804 { session.playing = false }
            return deadline + .milliseconds(100)
        }
        let notice = session.daily!
        precondition(notice.report.day == 1 && notice.report.title == "Day 1 is done" && notice.remaining == .seconds(15))
        precondition(session.visibleDay != nil)
        precondition(!session.commutes.needsSample(from: 57, to: 59))
        precondition(session.commutes.needsSample(from: 59, to: 63))
        session.daily = nil
        let slower = CommuteSample(count: 3, before: 31, after: 42, faster: 1)
        session.commutes.receive(CommuteSample(count: 2, before: 31, after: 42, faster: 1))
        precondition(session.visibleCommutes == nil)
        session.daily = notice
        session.commutes.receive(slower)
        precondition(session.visibleCommutes == nil)
        session.reward = town.game.levelUpWindow(reward: town.game.progression().mission!.next)
        precondition(session.daily == nil)
        precondition(session.visibleCommutes == nil)
        session.reward = nil
        precondition(session.visibleCommutes == slower)
        precondition(slower.averages.hasPrefix("Average 31") && slower.averages.contains("before · 42"))
        session.commutes = .dismissed
        precondition(!session.commutes.needsSample(from: 59, to: 63))
        precondition(session.commutes.needsSample(from: 63, to: 63))
        session.commutes.receive(slower)
        precondition(session.visibleCommutes == nil)
        session.commutes.receive(nil)
        session.commutes.receive(slower)
        precondition(session.visibleCommutes == nil)
        session.commutes = .waiting
        let quicker = CommuteSample(count: 4, before: 42, after: 31, faster: 3)
        session.commutes.receive(quicker)
        precondition(session.visibleCommutes == quicker)
        session.daily = notice
        session.toggleMenu()
        precondition(session.visibleDay == nil && !session.playing)
        session.toggleMenu()
        precondition(session.visibleDay?.id == notice.id)
        session.passDay(.seconds(3), id: notice.id)
        precondition(session.daily?.remaining == .seconds(12))
        session.passDay(.seconds(12), id: UUID())
        precondition(session.daily?.remaining == .seconds(12))
        session.passDay(.seconds(12), id: notice.id)
        precondition(session.daily == nil)
        session.play(at: .fastest)
        await session.play { deadline in
            if session.status!.tick > 1810 { session.playing = false }
            return deadline + .milliseconds(100)
        }
        precondition(session.daily == nil)
        session.load(.resume)
        await session.waitForInput()
        precondition(session.visibleCommutes == nil)
        let opened = await session.townProgress()!
        precondition(opened.dayReport?.day == 1 && session.daily == nil)
        precondition(opened.payRecord == opened.dayReport?.record && opened.payRecord.contains("Operating result"))
        precondition(opened.payRules.contains("on delivery"))
        let oldMap = session.map!
        session.daily = notice
        session.load(.new(.classic(.hamlet), name: "Another town"))
        await session.waitForInput()
        precondition(session.daily == nil && session.camera == nil)
        let delay = JunctionDelay(x: 20, y: 30, level: 0, lost: 90)
        precondition(delay.words == "2 cars held up")
        session.toggleMenu()
        session.guide(.locate(x: delay.x, y: delay.y), on: oldMap)
        precondition(session.camera == nil)
        let map = session.map!
        session.guide(.locate(x: delay.x, y: delay.y), on: map)
        precondition(!session.playing && session.camera == Camera(x: 20, y: 30, zoom: 1.5))
        // Take the words from Rust. Only the line that leads somewhere is ours.
        var day = opened.dayReport!
        day.note = DayNote(text: "Worst junction: 2 cars held up", link: .junction(x: delay.x, y: delay.y))
        func midnight(_ report: DayReport?) -> Midnight {
            Midnight(revision: map.snapshot.revision,
                     result: DayResult(day: 1, workers: 0, onTime: 0, earned: 80, upkeep: 85), worst: delay, report: report)
        }
        precondition(DailyNotice(midnight(nil)) == nil)
        let card = DailyNotice(midnight(day))!
        precondition(card.note(at: map.snapshot.revision)?.hint == "Show on the map")
        precondition(card.note(at: map.snapshot.revision + 1) == nil)
        day.note = DayNote(text: "3 loads delivered today.", link: .roadReport)
        let roads = DailyNotice(midnight(day))!
        precondition(roads.note(at: map.snapshot.revision + 1)?.hint == "Show road report")
        session.daily = roads
        session.camera = nil
        precondition(session.followDay(roads) && session.camera == nil && session.daily == nil)
        session.daily = card
        session.camera = nil
        precondition(!session.followDay(card))
        precondition(session.camera?.x == 20 && session.daily == nil)
        session.daily = card
        session.street()
        session.touch(Stroke(CGPoint(x: 400, y: 500), zoom: 1), ended: true)
        session.touch(Stroke(CGPoint(x: 560, y: 500), zoom: 1), ended: true)
        await session.waitForInput()
        precondition(session.canUndo && session.map !== map)
        session.stopDrawing()
        session.camera = nil
        precondition(!session.followDay(card) && session.camera == nil)
        session.toggleMenu()
        session.guide(.locate(x: 40, y: 50), on: map)
        precondition(session.camera == nil && session.canUndo)
        try await checkLevelWindow(store: store, river: river)
    }

    // The level up window holds the clock and gives it back as it was,
    // however the player closes it.
    @MainActor
    private static func checkLevelWindow(store: TownStore, river: Data) async throws {
        let town = try store.add(river)
        let window = town.game.levelUpWindow(reward: town.game.progression().mission!.next)
        _ = town.game.advance(steps: 1798)
        try store.save(town)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()

        // The window waits behind the menu while the clock passes midnight.
        session.toggleMenu()
        session.reward = window
        session.play(at: .fastest)
        await session.play { deadline in
            if session.status!.tick > 1804 { session.playing = false }
            return deadline + .milliseconds(100)
        }
        session.playing = true
        session.toggleMenu()
        precondition(session.visibleReward == window && session.visibleDay == nil && !session.playing)
        // No step runs behind it, so no other level can take its place.
        let tick = session.status!.tick
        await session.play { $0 }
        precondition(session.status!.tick == tick && session.reward == window)
        session.reward = nil
        precondition(session.playing)
        precondition(session.visibleDay?.report.day == 1, "A new level loses the day that ended with it")

        // A building from the window stills the map only until the player is
        // done with it. So does planning a second town.
        let actions: [() -> Void] = [
            { session.buildings(.place(window.buildings[0].model)) },
            { session.toggleMenu(); session.planningAreas = true },
        ]
        for action in actions {
            session.reward = window
            precondition(!session.playing)
            session.reward = nil
            action()
            precondition(!session.playing)
            if session.planningAreas {
                session.planningAreas = false
                session.toggleMenu()
            } else {
                session.stopDrawing()
            }
            await session.waitForInput()
            precondition(session.playing)
        }

        // A pause holds, before the window opens or while it is open. The
        // app pauses the same way when the player leaves it.
        session.playing = false
        session.reward = window
        session.reward = nil
        precondition(!session.playing)
        session.playing = true
        session.reward = window
        session.playing = false
        session.reward = nil
        precondition(!session.playing)

        // Another town never keeps the window or its hold on the clock.
        session.reward = window
        session.load(.resume)
        await session.waitForInput()
        precondition(session.reward == nil && !session.playing)
        session.play(at: .normal)
        precondition(session.playing)
        session.reward = window
        session.load(.restore(try town.export()))
        await session.waitForInput()
        precondition(session.reward == nil && session.playing)
        session.playing = false
    }
}
