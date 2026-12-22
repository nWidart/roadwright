import Foundation

// Decode the same report as the web finance window.
struct Accounts: Decodable {
    let cash: Int
    let free: Bool
    let unfunded: Int
    let today: Activity
    let todayNet: Int
    let days: [Statement]
    let previous: Previous?
    let forecast: Forecast
    // The words of the web game about these numbers.
    private(set) var notes: FinanceNotes?

    private enum CodingKeys: CodingKey {
        case cash, free, unfunded, today, todayNet, days, previous, forecast
    }

    init(game: Game) throws {
        self = try JSONDecoder().decode(Self.self, from: Data(game.accounts().utf8))
        notes = game.financeNotes()
    }

    func notes(for day: Int) -> DayNotes? { notes?.days.first { $0.day == day } }

    struct Activity: Decodable {
        let deliveries, letters, grants, fares, funding, costs, purchases, roads: Int
    }

    struct Assessment: Decodable {
        let residential, commercial, maintenance: Int
    }

    struct Statement: Decodable {
        let day: Int
        let free: Bool
        let activity: Activity
        let assessment: Assessment
        let base, workers, toll, relief, operating, net: Int
    }

    // Some older saves only have a midnight payment and possibly a ledger.
    struct Previous: Decodable {
        let day, earned: Int
        let activity: Activity?
        let net: Int?
    }

    struct Forecast: Decodable {
        let samples, base, workers, toll, deliveries, transit: Int
        let assessment: Assessment
        let service, operating: Double
    }
}

struct AccountEntry {
    let title: String
    let amount: Int
}

extension Array where Element == AccountEntry {
    var income: Int { reduce(0) { $0 + Swift.max(0, $1.amount) } }
    var expenses: Int { reduce(0) { $0 - Swift.min(0, $1.amount) } }
}

extension Accounts.Activity {
    var entries: [AccountEntry] {
        [
            .init(title: "Deliveries", amount: deliveries),
            .init(title: "Bus fares", amount: fares),
            .init(title: "Transit funding", amount: funding),
            .init(title: "Bus service", amount: -costs),
            .init(title: "Level grants", amount: grants),
            .init(title: "Letters", amount: letters),
            .init(title: "Roads after refunds", amount: -roads),
            .init(title: "Bus purchases", amount: -purchases),
        ]
    }
}

extension Accounts {
    var todayEntries: [AccountEntry] { days.isEmpty ? today.firstDay : today.entries }
}

extension Accounts.Activity {
    // Until the first day has ended the web adds up fares and funding, and
    // level grants and letters.
    var firstDay: [AccountEntry] {
        [
            .init(title: "Deliveries", amount: deliveries),
            .init(title: "Fares and transit funding", amount: fares + funding),
            .init(title: "Bus service", amount: -costs),
            .init(title: "Levels and letters", amount: grants + letters),
            .init(title: "Roads after refunds", amount: -roads),
            .init(title: "Bus purchases", amount: -purchases),
        ]
    }
}

extension Accounts.Statement {
    var entries: [AccountEntry] {
        var rows = activity.entries
        rows += [
            .init(title: "Daily grant", amount: base),
            .init(title: "On-time workers", amount: workers),
            .init(title: "Tolls", amount: toll),
            .init(title: "Residential tax", amount: assessment.residential),
            .init(title: "Commercial tax", amount: assessment.commercial),
            .init(title: "Road upkeep", amount: -assessment.maintenance),
        ]
        if relief > 0 { rows.append(.init(title: "Repair relief", amount: relief)) }
        return rows
    }
}

func dollars(_ value: Double, signed: Bool = true) -> String {
    let sign = value < 0 ? "−" : signed && value > 0 ? "+" : ""
    return sign + "$" + abs(value).formatted()
}

// Follows a price, as in the web game. Most small edits change nothing.
func upkeepNote(_ daily: Int32) -> String {
    daily == 0 ? "" : " · \(dollars(Int(daily)))/day upkeep"
}

func dollars(_ value: Int, signed: Bool = true) -> String {
    dollars(Double(value), signed: signed)
}

// All daily bars meet at zero, even when every day made a loss.
struct AccountScale {
    static let height: CGFloat = 54
    let zero: CGFloat
    private let unit: CGFloat

    init(_ values: [Int]) {
        let high = max(0, values.max() ?? 0)
        let low = min(0, values.min() ?? 0)
        unit = Self.height / CGFloat(max(1, high - low))
        zero = high == low ? Self.height / 2 : CGFloat(high) * unit
    }

    func length(_ value: Int) -> CGFloat { CGFloat(abs(value)) * unit }
}
