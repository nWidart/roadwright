import Foundation

extension LayoutChoice {
    var interchange: Bool { !illustration.isEmpty }
    var group: UInt32 { interchange ? 1 : 0 }
    var hint: String {
        interchange ? "Tap open land or a straight highway · Drag to rotate"
            : "Tap a road, junction or open ground"
    }
}

struct LayoutSite {
    let point: CGPoint
    let angle: Float

    // Turn the interchange around the press in five-degree steps.
    // A roundabout follows the finger all the way to release.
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
    var canBuild: Bool { released && preview?.allowed == true }
}
