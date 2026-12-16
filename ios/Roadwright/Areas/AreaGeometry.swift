import CoreGraphics

// Combine adjacent cells into strips. Only the exposed edges get a stroke.
struct AreaBorder {
    let fill = CGMutablePath()
    let edge = CGMutablePath()
    let pin: TownPin

    init(_ area: MapArea) {
        var sum = CGPoint.zero
        for cell in area.cells {
            let x = CGFloat(cell.x) * cellMetres, y = CGFloat(cell.y) * cellMetres
            let right = x + cellMetres, bottom = y + cellMetres
            sum.x += (x + right) / 2
            sum.y += (y + bottom) / 2
            if !area.cells.contains(AreaCell(cell.x - 1, cell.y)) {
                var end = cell.x + 1
                while area.cells.contains(AreaCell(end, cell.y)) { end += 1 }
                fill.addRect(CGRect(x: x, y: y, width: CGFloat(end - cell.x) * cellMetres, height: cellMetres))
                edge.move(to: CGPoint(x: x, y: y))
                edge.addLine(to: CGPoint(x: x, y: bottom))
            }
            if !area.cells.contains(AreaCell(cell.x + 1, cell.y)) {
                edge.move(to: CGPoint(x: right, y: y))
                edge.addLine(to: CGPoint(x: right, y: bottom))
            }
            for dy in [-1, 1] where !area.cells.contains(AreaCell(cell.x, cell.y + dy)) {
                let side = dy == -1 ? y : bottom
                edge.move(to: CGPoint(x: x, y: side))
                edge.addLine(to: CGPoint(x: right, y: side))
            }
        }
        let n = CGFloat(max(1, area.cells.count))
        pin = TownPin(id: area.id, name: area.name, x: sum.x / n, y: sum.y / n)
    }
}

// Keep labels upright. Crowded pins keep their dots until the player zooms in.
struct AreaLabels {
    let bounds: CGRect
    private var used: [CGRect]

    init(bounds: CGRect, dots: [CGPoint]) {
        self.bounds = bounds
        used = dots.map { CGRect(x: $0.x - 6, y: $0.y - 6, width: 12, height: 12) }
    }

    mutating func place(at point: CGPoint, width: CGFloat) -> CGRect? {
        guard bounds.contains(point) else { return nil }
        let x = max(bounds.minX + 4, min(bounds.maxX - width - 4, point.x - width / 2))
        for y in [point.y - 36, point.y + 10] {
            let frame = CGRect(x: x, y: y, width: width, height: 26)
            if bounds.contains(frame) && !used.contains(where: { $0.intersects(frame) }) {
                used.append(frame.insetBy(dx: -4, dy: -2))
                return frame
            }
        }
        return nil
    }
}
