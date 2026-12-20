#if ORBIT_EXPLORATION
import CoreGraphics
import Foundation

extension OrbitCamera {
    mutating func fitAreas(_ frame: CGRect, in size: CGSize) {
        // Leave the map controls and the two-line hint clear of the border.
        let room = CGRect(x: 8, y: 60, width: max(1, size.width - 16), height: max(1, size.height - 110))
        let center = CGPoint(x: size.width / 2, y: size.height / 2)
        self = Self.fitting(frame.insetBy(dx: -70, dy: -70), in: room, center: center,
                            angle: angle, elevation: elevation)
    }
}

// Fit a square of tile buttons exactly inside the width of the sheet.
// Unlike a town, the grid has no roofs and no margin above its north corner.
struct OrbitAreaGrid {
    let angle: Double
    let elevation: Double
    var scale: Double { 1 / (abs(cos(angle)) + abs(sin(angle))) }
    var squash: Double { sin(elevation) }

    func transform(width: CGFloat) -> CGAffineTransform {
        let half = width / 2
        let view = OrbitCamera(camera: Camera(x: half, y: half, zoom: scale), angle: angle, elevation: elevation)
        return OrbitHighway.ground(camera: view, center: CGPoint(x: half, y: half * squash))
    }
}
#endif
