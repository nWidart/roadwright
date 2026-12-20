import CoreGraphics
import Foundation

func checkOrbitAreas() {
    let report = AreaReport(plan: nil, region: [], areas: [], plots: [], commutes: [], visits: [])
    let play = OrbitCamera(camera: Camera(x: 809, y: -130, zoom: 3))
    for size in [CGSize(width: 320, height: 502), CGSize(width: 720, height: 224)] {
        let center = CGPoint(x: size.width / 2, y: size.height / 2)
        for angle in [0.0, .pi / 4, -.pi / 2, 5.6] {
            for elevation in [0.44, 1.25] {
                var view = play
                view.angle = angle
                view.elevation = elevation
                let region = CGRect(x: -125, y: 0, width: 650, height: 350)
                view.fitAreas(region, in: size)
                let ground = OrbitHighway.ground(camera: view, center: center)
                let footprint = region.applying(ground)
                precondition(footprint.minY >= 52 && footprint.maxY <= size.height - 42)
                precondition(footprint.minX >= 0 && footprint.maxX <= size.width)
                precondition(view.angle == angle && view.elevation == elevation)

                // Paint the same cells that lie under the tilted preview.
                var draft = AreaDraft(report: report, parent: 0)
                draft.brush = .box
                let a = CGPoint(x: -12, y: 12).applying(ground)
                let b = CGPoint(x: 37, y: 37).applying(ground)
                draft.begin(view.world(a, center: center))
                draft.move(view.world(b, center: center))
                draft.finish()
                precondition(draft.area.cells.count == 6)
                precondition(AreaBorder(draft.area).fill.boundingBoxOfPath ==
                    CGRect(x: -25, y: 0, width: 75, height: 50))
                let painted = draft.area
                let town = AreaReport(plan: nil, region: [], areas: [painted], plots: [], commutes: [], visits: [])
                var district = AreaDraft(report: town, parent: painted.id)
                district.brush = .box
                district.begin(view.world(a, center: center))
                district.finish()
                let nested = AreaReport(plan: nil, region: [], areas: [painted, district.area],
                                        plots: [], commutes: [], visits: [])
                precondition(nested.hit(view.world(a, center: center))?.id == district.area.id)
                precondition(nested.hit(view.world(b, center: center))?.id == painted.id)
                draft.mode = .erase
                draft.begin(view.world(a, center: center))
                precondition(draft.area.cells.count == 5)
                draft.finish(cancelled: true)
                precondition(draft.area == painted)
                draft.undo()
                precondition(draft.area.cells.isEmpty)

                // The tile buttons and terrain must share the same centre and heading.
                let grid = OrbitAreaGrid(angle: angle, elevation: elevation)
                let width = 260.0
                let tile = CGPoint(x: 182, y: 78)
                let transform = grid.transform(width: width)
                let square = CGRect(x: 0, y: 0, width: width, height: width)
                let frame = square.applying(transform)
                precondition(abs(frame.minX) < 0.001 && abs(frame.minY) < 0.001)
                precondition(abs(frame.width - width) < 0.001 && abs(frame.height - width * grid.squash) < 0.001)
                let map = OrbitCamera(camera: Camera(x: 130, y: 130, zoom: grid.scale),
                                      angle: angle, elevation: elevation)
                let target = map.project(tile, center: CGPoint(x: frame.midX, y: frame.midY))
                let hit = target.applying(transform.inverted())
                precondition(hypot(hit.x - tile.x, hit.y - tile.y) < 0.001)
            }
        }
    }
    precondition(play.camera == Camera(x: 809, y: -130, zoom: 3))
}
