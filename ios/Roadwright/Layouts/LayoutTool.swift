import Foundation

extension LayoutChoice {
    var interchange: Bool { !illustration.isEmpty }
    var group: UInt32 { turn != nil ? 2 : interchange ? 1 : 0 }
    var hint: String {
        if let turn {
            return turn == 0 ? "Tap a junction or the middle of a road"
                : "Tap a junction or tap on the road, just off centre on the side you want"
        }
        return interchange ? "Dry land or straight highway · Drag to rotate in 1° steps · Two fingers to pan"
            : "Tap a road, junction or open ground"
    }
}

struct LayoutSite {
    let point: CGPoint
    let degrees: Int
    let zoom: CGFloat
    let reach: Float

    // A drag picks a new heading. A tap only moves the centre.
    init(_ choice: LayoutChoice?, _ stroke: Stroke, degrees: Int = 0) {
        zoom = stroke.zoom
        reach = stroke.reach
        if choice?.interchange == true && stroke.dragged {
            point = stroke.origin
            let direction = atan2(stroke.point.y - point.y, stroke.point.x - point.x)
            self.degrees = (Int((direction * 180 / .pi).rounded()) + 360) % 360
        } else {
            point = stroke.point
            self.degrees = choice?.interchange == true ? degrees : 0
        }
    }
}

struct LayoutTool {
    var preview: LayoutPreview?
    var released = false
    var site: LayoutSite?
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

    func preview(in game: Game, site: LayoutSite) -> LayoutPreview? {
        switch self {
        case .catalogue(let choice):
            return game.previewLayout(index: choice.index, x: Float(site.point.x),
                y: Float(site.point.y), reach: site.reach, angle: Float(site.degrees) * .pi / 180)
        case .parallel(let spacing):
            return game.previewParallel(x: Float(site.point.x), y: Float(site.point.y), spacing: Float(spacing))
        }
    }
}

extension Session {
    var layoutRequest: LayoutRequest? {
        if bar == .street && roadMode == .parallel { return .parallel(parallelSpacing) }
        return layoutChoice.map(LayoutRequest.catalogue)
    }
}
