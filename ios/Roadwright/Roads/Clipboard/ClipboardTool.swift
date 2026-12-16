import Foundation

enum ClipboardAction {
    case copy, cut, paste

    func apply(to game: Game, id: UInt64) -> Bool {
        switch self {
        case .copy, .cut: game.takeArea(id: id, cut: self == .cut)
        case .paste: game.placeArea(id: id)
        }
    }
}

struct ClipboardTool {
    var roads = true
    var buildings = true
    var contents: String?
    var pasting = false
    var busy = false
    var first: CGPoint?
    var box: CGRect?
    var destination: CGPoint?
    var hover: CGRect?
    var moving = false
    var preview: ClipboardPreview?

    var hasCopy: Bool { contents != nil }
    var canTake: Bool { !pasting && !moving && box != nil && preview?.allowed == true }
    var canPaste: Bool { pasting && !moving && destination != nil && preview?.allowed == true }
    var selection: CGRect? { moving ? hover : box }
    var hasSelection: Bool { first != nil || box != nil || destination != nil }

    var target: ClipboardTarget? {
        if pasting, let destination {
            return .paste(x: Float(destination.x), y: Float(destination.y))
        }
        guard let selection else { return nil }
        return .box(ax: Float(selection.minX), ay: Float(selection.minY),
                    bx: Float(selection.maxX), by: Float(selection.maxY),
                    roads: roads, buildings: buildings)
    }

    // Only a release fixes a corner or a destination. A second finger can
    // interrupt a drag without losing the previous box or paste position.
    mutating func touch(_ stroke: Stroke, ended: Bool) -> ClipboardTarget? {
        moving = !ended
        let point = stroke.point
        if pasting {
            if ended { destination = point }
            return .paste(x: Float(point.x), y: Float(point.y))
        }
        let start = first ?? stroke.origin
        hover = CGRect(x: start.x, y: start.y, width: point.x - start.x, height: point.y - start.y).standardized
        if ended {
            if first == nil && !stroke.dragged {
                first = point
                box = nil
            } else {
                box = hover
                first = nil
            }
            hover = nil
        }
        return target
    }

    mutating func reset(pasting: Bool) {
        self = ClipboardTool(roads: roads, buildings: buildings, contents: contents, pasting: pasting, busy: busy)
    }
}

extension ClipboardPreview {
    var summary: String {
        var items: [String] = []
        if !roads.isEmpty { items.append(roads.count == 1 ? "1 segment" : "\(roads.count) segments") }
        if !plots.isEmpty { items.append(plots.count == 1 ? "1 building" : "\(plots.count) buildings") }
        return items.joined(separator: " · ")
    }
}

extension Session {
    func filterClipboard(roads: Bool, buildings: Bool) {
        guard bar == .clipboard, !clipboard.pasting, !clipboard.busy, !clipboard.moving else { return }
        clipboard.roads = roads
        clipboard.buildings = buildings
        previewClipboard(clipboard.target)
    }

    func newSelection() {
        guard bar == .clipboard, !clipboard.busy else { return }
        clipboard.reset(pasting: false)
        cancelTouch()
    }

    func resumePaste() {
        guard bar == .clipboard, clipboard.hasCopy, !clipboard.busy else { return }
        clipboard.reset(pasting: true)
        cancelTouch()
    }

    func backClipboard() {
        if clipboard.hasSelection {
            clipboard.reset(pasting: clipboard.pasting)
            cancelTouch()
        } else {
            stopDrawing()
        }
    }

    func takeArea(cut: Bool, id: UInt64) {
        guard clipboard.canTake, clipboard.preview?.id == id else { return }
        commitClipboard(cut ? .cut : .copy)
    }

    func pasteArea() {
        guard clipboard.canPaste else { return }
        commitClipboard(.paste)
    }
}
