import CoreGraphics
import Foundation

struct AreaEdit {
    let report: AreaReport
    let areas: [MapArea]
}

struct AreaDraft {
    enum Mode: String, CaseIterable { case paint = "Paint", erase = "Erase", pan = "Pan" }
    enum Brush: Int, CaseIterable {
        case small = 50, medium = 150, large = 300, box = 0
        var title: String { self == .box ? "Box" : "\(rawValue * 2) m" }
    }

    var area: MapArea
    var mode = Mode.paint
    var brush: Brush
    private let parent: MapArea?
    private var protected = Set<AreaCell>()
    private var history: [Set<AreaCell>] = []
    private var before: Set<AreaCell>?
    private var origin = CGPoint.zero
    private(set) var cursor: CGPoint?
    private(set) var warning: String?
    var canUndo: Bool { before == nil && !history.isEmpty }

    init(report: AreaReport, parent id: Int, existing: MapArea? = nil) {
        parent = report.areas.first { $0.id == id }
        brush = id == 0 ? .medium : .small
        let kind = id == 0 ? "Town" : "District"
        var number = 1
        while report.areas.contains(where: { $0.name.lowercased() == "\(kind) \(number)".lowercased() }) {
            number += 1
        }
        var next = (report.areas.map(\.id).max() ?? 0) + 1
        if next > UInt32.max {
            next = 1
            while report.areas.contains(where: { $0.id == next }) { next += 1 }
        }
        area = existing ?? MapArea(id: next, parent: id, name: "\(kind) \(number)")
        for other in report.areas where other.id != area.id && (other.parent == id || other.parent == area.id) {
            protected.formUnion(other.cells)
        }
    }

    func plan(in report: AreaReport, removing: Bool = false) -> AreaEdit {
        if removing {
            let kept = report.areas.filter { $0.id != area.id && $0.parent != area.id }
            return AreaEdit(report: report, areas: kept)
        }
        var plan = report.areas
        var updated = area
        updated.name = updated.name.trimmingCharacters(in: .whitespacesAndNewlines)
        if let index = plan.firstIndex(where: { $0.id == area.id }) { plan[index] = updated }
        else { plan.append(updated) }
        return AreaEdit(report: report, areas: plan)
    }

    var hint: String {
        if mode == .pan { return "Drag to pan · Pinch to zoom" }
        if let warning { return warning }
        if brush == .box, let cursor {
            let a = areaCell(origin), b = areaCell(cursor)
            return "\((abs(a.x - b.x) + 1) * 25) × \((abs(a.y - b.y) + 1) * 25) m"
        }
        if mode == .erase { return "Erase inside the border · Districts are protected" }
        if let parent { return "Paint inside \(parent.name)" }
        return brush == .box ? "Drag between opposite corners" : "Other towns and districts are protected"
    }

    mutating func begin(_ p: CGPoint) {
        before = area.cells
        origin = p
        cursor = p
        warning = nil
        move(p)
    }

    mutating func move(_ p: CGPoint) {
        guard let cursor, let before, warning == nil else { return }
        let start = brush == .box ? origin : cursor
        let r = CGFloat(brush.rawValue)
        let low = areaCell(CGPoint(x: min(start.x, p.x) - r, y: min(start.y, p.y) - r))
        let high = areaCell(CGPoint(x: max(start.x, p.x) + r, y: max(start.y, p.y) + r))
        guard (high.x - low.x + 1) * (high.y - low.y + 1) <= 150_000 else {
            warning = "Zoom in or paint a smaller area."
            area.cells = before
            return
        }
        if brush == .box { area.cells = before }
        self.cursor = p
        // Sweep between touch samples so quick drags leave no holes.
        let dx = p.x - start.x, dy = p.y - start.y
        let lengthSquared = max(CGFloat.ulpOfOne, dx * dx + dy * dy)
        for x in low.x...high.x {
            for y in low.y...high.y {
                let cell = AreaCell(x, y)
                if protected.contains(cell) || parent?.cells.contains(cell) == false { continue }
                if r > 0 {
                    let u = (CGFloat(x) + 0.5) * cellMetres - start.x
                    let v = (CGFloat(y) + 0.5) * cellMetres - start.y
                    let t = min(1, max(0, (u * dx + v * dy) / lengthSquared))
                    if hypot(u - t * dx, v - t * dy) > r { continue }
                }
                if mode == .erase { area.cells.remove(cell) } else { area.cells.insert(cell) }
            }
        }
    }

    mutating func finish(cancelled: Bool = false) {
        guard let before else { return }
        if cancelled { area.cells = before }
        else if area.cells.count != before.count {
            history.append(before)
            if history.count > 20 { history.removeFirst() }
        } else if warning == nil && area.cells.isEmpty && mode == .paint {
            warning = parent == nil ? "Paint outside other towns." : "Paint inside this town, outside other districts."
        }
        cursor = nil
        self.before = nil
    }

    mutating func undo() {
        guard canUndo, let cells = history.popLast() else { return }
        area.cells = cells
        warning = nil
    }
}
