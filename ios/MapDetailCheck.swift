import CoreGraphics
import Foundation

func checkMapDetail() {
    // The first step past the iPhone's full-town bitmap used to redraw all
    // of Alderhaven synchronously. A crop can cover it at screen resolution.
    let world = CGRect(x: -2608, y: -2608, width: 5216, height: 5216)
    let base = MapImageRegion(world: world, pixels: CGSize(width: 2560, height: 2560))
    let screen = CGSize(width: 1290, height: 2796)
    for size in [screen, CGSize(width: screen.height, height: screen.width),
                 CGSize(width: 2064, height: 2752)] {
        for zoom in [0.17963, 0.26, 0.43, 0.64] {
            let scale = zoom * 3
            let visible = CGRect(x: -size.width / scale / 2, y: -size.height / scale / 2,
                                 width: size.width / scale, height: size.height / scale)
            let detail = MapImageRegion.detail(in: world, visible: visible, scale: scale)!
            precondition(detail.covers(visible, scale: scale))
            precondition(world.contains(detail.world))
            precondition(detail.pixels.width * detail.pixels.height <= 2560 * 2560)
            precondition(!base.covers(visible, scale: scale))
            precondition(!detail.covers(visible.offsetBy(dx: 1200, dy: 0), scale: scale))
        }
    }
    precondition(base.covers(world, scale: 0.15785 * 3))
    // A small pan or pinch can finish using the crop already in flight.
    let center = CGRect(x: -600, y: -1200, width: 1200, height: 2400)
    let detail = MapImageRegion.detail(in: world, visible: center, scale: 1)!
    precondition(detail.covers(center.offsetBy(dx: 65, dy: 80), scale: 1.05))
    precondition(!detail.covers(center, scale: 1.4))
    let edge = CGRect(x: -3000, y: 2000, width: 1900, height: 3000)
    let crop = MapImageRegion.detail(in: world, visible: edge, scale: 1)!
    precondition(crop.covers(edge.intersection(world), scale: 1))
    precondition(world.contains(crop.world))
    precondition(MapImageRegion.detail(in: world, visible: edge.offsetBy(dx: 8000, dy: 0), scale: 1) == nil)
    precondition(MapImageRegion.detail(in: world, visible: world, scale: 2) == nil)
}
