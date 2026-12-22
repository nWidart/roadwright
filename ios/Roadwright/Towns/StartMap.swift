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
        slots.suggestedName(title)
    }
}

extension Array where Element == Slot {
    func containsName(_ title: String) -> Bool {
        contains { $0.title.lowercased() == title.lowercased() }
    }

    // A name for one more town.
    func accepts(_ title: String) -> Bool {
        !title.isEmpty && title.utf16.count <= Town.nameLimit && !containsName(title)
    }

    func suggestedName(_ title: String, copy: Bool = false) -> String {
        let used = Set(map { $0.title.lowercased() })
        var number = 1
        while true {
            let suffix = (copy ? " copy" : "") + (number == 1 ? "" : " \(number)")
            var base = title
            while base.utf16.count + suffix.utf16.count > Town.nameLimit { base.removeLast() }
            let candidate = base + suffix
            if !used.contains(candidate.lowercased()) { return candidate }
            number += 1
        }
    }
}
