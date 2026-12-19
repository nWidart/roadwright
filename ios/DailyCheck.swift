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
        precondition(notice.result.day == 1 && notice.remaining == .seconds(15))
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
        session.reward = town.game.progression().mission!.next
        precondition(session.visibleDay == nil)
        session.daily = nil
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
        precondition(opened.lastDay?.day == 1 && session.daily == nil)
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
        let report = Midnight(revision: map.snapshot.revision,
            result: DayResult(day: 1, workers: 0, onTime: 0, earned: 80, upkeep: 85), worst: delay)
        let ledger = """
            {"midnight":{"relief":10},"last":{"deliveries":0,"letters":0,"grants":0,"fares":6,
             "funding":2,"costs":10,"purchases":0,"roads":0}}
            """
        let card = DailyNotice(report, finances: ledger)
        precondition(card.extra == "Repair relief $10 · Buses −$2")
        precondition(card.result.payment == "−$5 after $85 upkeep" && card.result.attendance == "Nobody had a shift")
        precondition(DayResult(day: 1, workers: 1, onTime: 0, earned: 0, upkeep: 0).payment == "Free build · No payment")
        let paid = DayResult(day: 1, workers: 3, onTime: 3, earned: 101, upkeep: 5)
        precondition(paid.payment == "+$96 after $5 upkeep" && paid.attendance == "3 of 3 workers on time")
        session.daily = card
        session.camera = nil
        session.locateWorst(card)
        precondition(session.camera?.x == 20 && session.daily == nil)
        session.daily = card
        session.street()
        session.touch(Stroke(CGPoint(x: 400, y: 500), zoom: 1), ended: true)
        session.touch(Stroke(CGPoint(x: 560, y: 500), zoom: 1), ended: true)
        await session.waitForInput()
        precondition(session.canUndo && session.map !== map)
        session.stopDrawing()
        session.camera = nil
        session.locateWorst(card)
        precondition(session.camera == nil)
        session.toggleMenu()
        session.guide(.locate(x: 40, y: 50), on: map)
        precondition(session.camera == nil && session.canUndo)
    }
}
