import Foundation

struct HistoryPlot {
    let low, high: Double?
    private(set) var lines = [[CGPoint]]()

    init(_ values: [Double?]) {
        let known = values.compactMap { $0 }
        low = known.min()
        high = known.max()
        guard let low, let high else { return }
        for (i, reading) in values.enumerated() {
            guard let reading else { continue }
            if i == 0 || values[i - 1] == nil { lines.append([]) }
            let x = values.count == 1 ? 1 : Double(i) / Double(values.count - 1)
            let y = high == low ? 0.5 : (high - reading) / (high - low)
            lines[lines.count - 1].append(CGPoint(x: x, y: y))
        }
    }
}

struct ReadingWindow {
    let samples: [TownReading]
    let index: Int

    init(_ history: [TownReading], hours: Int, selection: Int?) {
        samples = Array(history.suffix(hours * 2 + 1))
        index = min(selection ?? samples.count, samples.count - 1)
    }

    var last: Int { samples.count - 1 }
    var fraction: CGFloat { last > 0 ? CGFloat(index) / CGFloat(last) : 1 }

    func nearest(_ fraction: CGFloat) -> Int {
        Int((max(0, min(1, fraction)) * CGFloat(last)).rounded())
    }
}
