import UIKit

// During play only a change of band, paths or camera needs a repaint.
// The vehicle animation runs independently above this layer.
final class OverlayView: UIView {
    private var overlay: TrafficOverlay?
    private var camera: Camera?
    private var scene: FlatScene?

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        isOpaque = false
        isHidden = true
        contentMode = .redraw
    }

    required init?(coder: NSCoder) { nil }

    func update(_ next: TrafficOverlay?, camera: Camera, scene: FlatScene?) {
        isHidden = next == nil
        guard let next else { overlay = nil; self.scene = nil; return }
        guard self.camera != camera || self.scene !== scene || overlay?.geometry !== next.geometry || overlay?.groups != next.groups
            || overlay?.filter != next.filter || overlay?.selected != next.selected || overlay?.survey !== next.survey
        else { return }
        self.camera = camera
        self.scene = scene
        overlay = next
        setNeedsDisplay()
    }

    override func draw(_ rect: CGRect) {
        guard let camera, let ctx = UIGraphicsGetCurrentContext() else { return }
        ctx.translateBy(x: bounds.midX, y: bounds.midY)
        ctx.scaleBy(x: camera.zoom, y: camera.zoom)
        ctx.translateBy(x: -camera.x, y: -camera.y)
        overlay?.draw(in: ctx, zoom: camera.zoom, decks: scene?.decks ?? [])
    }
}
