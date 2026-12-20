import Foundation

extension LayoutChoice {
    var interchange: Bool { !illustration.isEmpty }
    var group: UInt32 { turn != nil ? 2 : interchange ? 1 : 0 }
    var hint: String {
        if let turn {
            return turn == 0 ? "Tap a junction or the middle of a road"
                : "Tap a junction or tap on the road, just off centre on the side you want"
        }
        return interchange ? "Tap dry land or a straight highway · Leave 240 m each way"
            : "Tap a road, junction or open ground"
    }
}

struct LayoutSite {
    let point: CGPoint
    let angle: Float

    // Turn the interchange around the press in five-degree steps.
    // The other layouts follow the finger all the way to release.
    init(_ choice: LayoutChoice, _ stroke: Stroke) {
        if choice.interchange && stroke.dragged {
            point = stroke.origin
            let direction = atan2(stroke.point.y - point.y, stroke.point.x - point.x)
            let step = CGFloat.pi / 36
            angle = Float((direction / step).rounded() * step)
        } else {
            point = stroke.point
            angle = 0
        }
    }
}

struct LayoutTool {
    var preview: LayoutPreview?
    var released = false
    var stroke: Stroke?
    var canBuild: Bool { released && preview?.allowed == true }
}

// Parallel uses a road card but confirms the whole route like a layout.
enum LayoutRequest {
    case catalogue(LayoutChoice)
    case parallel(Int)

    var hint: String {
        switch self {
        case .catalogue(let choice): choice.hint
        case .parallel: "Tap beside a ground road · Slide to switch sides"
        }
    }

    func preview(in game: Game, stroke: Stroke) -> LayoutPreview? {
        switch self {
        case .catalogue(let choice):
            let site = LayoutSite(choice, stroke)
            return game.previewLayout(index: choice.index, x: Float(site.point.x),
                y: Float(site.point.y), reach: stroke.reach, angle: site.angle)
        case .parallel(let spacing):
            return game.previewParallel(x: Float(stroke.point.x), y: Float(stroke.point.y), spacing: Float(spacing))
        }
    }
}

extension Session {
    var layoutRequest: LayoutRequest? {
        if bar == .street && roadMode == .parallel { return .parallel(parallelSpacing) }
        return layoutChoice.map(LayoutRequest.catalogue)
    }
}
