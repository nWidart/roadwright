import UIKit

// During play only a change of band, paths or camera needs a repaint.
// The vehicle animation runs independently above this layer.
final class OverlayView: UIView {
    private var overlay: TrafficOverlay?
    private var camera: Camera?
    private var scene: FlatScene?
    private weak var study: MapStudy?
    private var field: CGImage?

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        isOpaque = false
        isHidden = true
        contentMode = .redraw
    }

    required init?(coder: NSCoder) { nil }

    func update(_ next: TrafficOverlay?, camera: Camera, scene: FlatScene?, study: MapStudy) {
        self.study = study
        isHidden = next == nil
        // A picture as large as the screen takes a lot of memory.
        guard let next else {
            (overlay, self.scene, field) = (nil, nil, nil)
            layer.contents = nil
            return
        }
        guard self.camera != camera || self.scene !== scene || overlay?.geometry !== next.geometry || overlay?.groups != next.groups
            || overlay?.filter != next.filter || overlay?.selected != next.selected || overlay?.survey !== next.survey
            || overlay?.freight != next.freight || field !== study.field?.image
        else { return }
        self.camera = camera
        self.scene = scene
        overlay = next
        field = study.field?.image
        setNeedsDisplay()
    }

    override func draw(_ rect: CGRect) {
        guard let camera, let ctx = UIGraphicsGetCurrentContext() else { return }
        let ground = camera.ground(center: CGPoint(x: bounds.midX, y: bounds.midY))
        ctx.saveGState()
        ctx.concatenate(ground)
        study?.drawField(in: ctx, decks: scene?.decks ?? [])
        overlay?.draw(in: ctx, zoom: camera.zoom, decks: scene?.decks ?? [])
        ctx.restoreGState()
        overlay?.drawNames(in: ctx, view: bounds, ground: ground)
    }
}
