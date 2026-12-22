import Foundation

extension Check {
    @MainActor
    static func checkAccounts(store: TownStore, river: Data) async throws {
        let mixed = AccountScale([-30, 0, 60])
        precondition(mixed.zero == 36 && mixed.length(-30) == 18 && mixed.length(60) == 36)
        precondition(AccountScale([0]).zero == 27 && AccountScale([0]).length(0) == 0)
        precondition(AccountScale([-35, -20]).zero == 0 && AccountScale([10, 25]).zero == 54)

        let refund = Accounts.Activity(deliveries: 3, letters: 150, grants: 100, fares: 6,
                                       funding: 9, costs: 60, purchases: 800, roads: -20)
        let entries = refund.entries
        precondition(entries.income == 288 && entries.expenses == 860)
        // Until a day has ended the web gives each of these pairs one row.
        let pairs = ["Fares and transit funding": 15, "Levels and letters": 250]
        let opened = refund.firstDay
        precondition(opened.map(\.title) == ["Deliveries", "Fares and transit funding", "Bus service",
                                             "Levels and letters", "Roads after refunds", "Bus purchases"])
        precondition(opened.allSatisfy { pairs[$0.title] == nil || pairs[$0.title] == $0.amount })
        precondition(opened.income == entries.income && opened.expenses == entries.expenses)
        for start in [StartMap.classic(.hamlet), .seed(3_733_755_443)] {
            let new = try Town(start: start, name: "New", sandbox: false)
            let first = try Accounts(game: new.game)
            precondition(first.todayEntries.map(\.title) == opened.map(\.title))
            _ = new.game.advance(steps: 1801)
            let second = try Accounts(game: new.game)
            precondition(second.todayEntries.map(\.title) == entries.map(\.title))
        }
        precondition(dollars(-2.5) == "−$" + 2.5.formatted())
        precondition(dollars(0) == "$0" && dollars(5) == "+$5")
        let town = try store.add(river)
        let game = town.game
        let before = game.save()
        let opening = try Accounts(game: game)
        precondition(game.save() == before)
        precondition(opening.cash == 3000 && opening.days.isEmpty && opening.previous == nil)
        precondition(opening.todayNet == 0 && opening.forecast.samples == 0)
        precondition(opening.notes!.weekTitle == "Cash in 7 days" && opening.notes!.warning.isEmpty)
        precondition(opening.notes!.forecast.hasPrefix("Variable income starts after a full day."))
        precondition(opening.notes!.rules.contains { $0.hasPrefix("Upkeep follows construction value.") })
        precondition(!opening.free && opening.unfunded == 0)

        let bridge = game.previewStreet(
            startX: 130, startY: 400, x: 370, y: 400, reach: 12, shape: .straight)!
        precondition(game.buildStreet(id: bridge.id))
        let spent = try Accounts(game: game)
        precondition(spent.today.roads == 240 && spent.todayNet == -240 && spent.cash == 2760)
        precondition(spent.forecast.assessment.maintenance == 5)
        let assessment = spent.forecast.assessment
        let fixed = 80 + assessment.residential + assessment.commercial - 5
        precondition(spent.notes!.week == Double(2760 + 7 * fixed))
        precondition(game.undo())
        let undone = try Accounts(game: game)
        precondition(undone.todayNet == 0 && undone.cash == opening.cash)
        precondition(game.redo())
        _ = game.advance(steps: 1801)
        let settled = try Accounts(game: game)
        let first = settled.days[0]
        precondition(first.day == 1 && !first.free && first.activity.roads == 240)
        precondition(first.activity.deliveries == 9 && first.workers == 12)
        precondition(first.entries.income == 110 && first.entries.expenses == 245)
        precondition(first.operating == 105 && first.net == -135)
        precondition(settled.notes(for: 1)!.title == "Day 1 · From dawn" && settled.notes(for: 2) == nil)
        precondition(settled.cash - opening.cash == first.net && settled.todayNet == 0)
        precondition(settled.forecast.samples == 0 && settled.previous == nil)

        _ = game.advance(steps: 7 * 2400)
        try store.save(town)
        let session = Session(store: store)
        session.load(.resume)
        let report = try await session.accounts()
        precondition(report.days.map(\.day) == Array(2...8))
        precondition(report.forecast.samples == 7 && report.cash == Int(session.status!.budget))
        // The rules of numbered maps compare one day with the last. River has none.
        precondition(report.notes!.days.map { Int($0.day) } == report.days.map(\.day))
        precondition(report.notes!.days.allSatisfy { $0.comparison.isEmpty })
        precondition(upkeepNote(0) == "" && upkeepNote(3) == " · +$3/day upkeep" && upkeepNote(-1) == " · −$1/day upkeep")
        precondition(report.days.contains { $0.activity.grants > 0 && $0.net > $0.operating })
        for day in report.days {
            precondition(day.entries.income - day.entries.expenses == day.net)
        }
        precondition(report.days.last?.day == Int(game.progression().lastDay!.day))
    }
}
