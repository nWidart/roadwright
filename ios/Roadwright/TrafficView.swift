import UIKit

// Only traffic and signal lamps change between edits. Keep the much larger
// terrain and street drawing in the map underneath this transparent view.
final class TrafficView: UIView {
    var render: ((CGContext) -> Void)?
    private var link: CADisplayLink?
    private var animating = false

    func update(playing: Bool, moving: Bool) {
        isHidden = !playing
        animating = playing && moving
        updateLink()
        if playing { setNeedsDisplay() }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        updateLink()
    }

    private func updateLink() {
        guard animating, window != nil else {
            link?.invalidate()
            link = nil
            return
        }
        guard link == nil else { return }
        let display = CADisplayLink(target: self, selector: #selector(refresh))
        display.preferredFramesPerSecond = 60
        display.add(to: .main, forMode: .common)
        link = display
    }

    @objc private func refresh() { setNeedsDisplay() }

    override func draw(_ rect: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext() else { return }
        render?(ctx)
    }
}
