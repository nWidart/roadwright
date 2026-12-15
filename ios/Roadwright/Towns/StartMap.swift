import Foundation

enum ClassicMap: String {
    case hamlet, river, freight, peak

    var title: String {
        switch self {
        case .hamlet: "Hamlet"
        case .river: "River crossing"
        case .freight: "Freight district"
        case .peak: "Morning peak"
        }
    }
}

enum StartMap: Equatable {
    case seed(UInt32)
    case classic(ClassicMap)

    init?(seedText: String) {
        let digits = seedText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard digits.allSatisfy({ $0.isASCII && $0.isNumber }), let seed = UInt32(digits) else {
            return nil
        }
        self = .seed(seed)
    }

    var title: String {
        switch self {
        case .seed(let seed): "Map \(seed)"
        case .classic(let map): map.title
        }
    }

    func suggestedName(in slots: [Slot]) -> String {
        let used = Set(slots.map { $0.title.lowercased() })
        var name = title
        var n = 2
        while used.contains(name.lowercased()) {
            name = "\(title) \(n)"
            n += 1
        }
        return name
    }
}
