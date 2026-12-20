import UIKit

// Above moving traffic. Touches always go to the map underneath.
final class LetterPins: UIView {
    private struct Pin: Equatable {
        let tip: CGPoint
        let heart: Bool
        let selected: Bool
        let opacity: CGFloat
        var payout: String?
    }

    private var pins: [Pin] = []
    private var expiry: Task<Void, Never>?

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        isOpaque = false
        contentMode = .redraw
    }

    required init?(coder: NSCoder) { nil }

    func update(_ session: Session, camera: Camera, center: CGPoint) {
        update(session) { mark in mark.tip(camera: camera, center: center) }
    }

    func update(_ session: Session, project: @escaping (LetterMark) -> CGPoint) {
        let mail = session.letters
        let now = ContinuousClock.now
        let next = mail.marks.map { mark in
            let tip = project(mark)
            switch mark {
            case .envelope(let letter):
                return Pin(tip: tip, heart: false, selected: session.selectedLetter?.writer == letter.writer,
                           opacity: 1)
            case .heart(let heart):
                let show = heart.paid > 0 && (mail.fresh[heart.at] ?? now) > now
                return Pin(tip: tip, heart: true, selected: false,
                    opacity: UIAccessibility.isReduceMotionEnabled ? 1 : min(1, CGFloat(heart.left) * 5),
                    payout: show ? dollars(Int(heart.paid)) : nil)
            }
        }
        guard pins != next else { return }
        pins = next
        setNeedsDisplay()
        expiry?.cancel()
        if let end = mail.fresh.values.filter({ $0 > now }).min() {
            expiry = Task { [weak self, weak session] in
                do { try await Task.sleep(until: end, clock: .continuous) } catch { return }
                if let session { self?.update(session, project: project) }
            }
        }
    }

    override func draw(_ rect: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext() else { return }
        let ink = paint(0x2b3350)
        for pin in pins {
            ctx.saveGState()
            defer { ctx.restoreGState() }
            ctx.translateBy(x: pin.tip.x, y: pin.tip.y)
            ctx.setAlpha(pin.opacity)
            let size: CGFloat = pin.heart ? 26 : 32
            let box = CGRect(x: -size / 2, y: -size - 7, width: size, height: size)
            let tail = UIBezierPath()
            tail.move(to: CGPoint(x: -6, y: -10))
            tail.addLine(to: .zero)
            tail.addLine(to: CGPoint(x: 6, y: -10))
            ink.setFill()
            tail.fill()
            let paper = UIBezierPath(roundedRect: box, cornerRadius: pin.heart ? size / 2 : 8)
            (pin.selected ? paint(0xffd94d) : paint(0xfffcf5)).setFill()
            paper.fill()
            ink.setStroke()
            paper.lineWidth = 2
            paper.stroke()
            let symbol = pin.heart ? "heart.fill" : "envelope.fill"
            let icon = UIImage(systemName: symbol)?.withTintColor(pin.heart ? paint(0xd73558) : ink,
                                                                  renderingMode: .alwaysOriginal)
            icon?.draw(in: box.insetBy(dx: 6, dy: pin.heart ? 6 : 8))
            if let payout = pin.payout {
                let text = payout as NSString
                let style: [NSAttributedString.Key: Any] = [
                    .foregroundColor: UIColor.white, .font: UIFont.boldSystemFont(ofSize: 14)
                ]
                let size = text.size(withAttributes: style)
                let label = CGRect(x: -size.width / 2, y: box.minY - size.height - 6,
                                   width: size.width, height: size.height)
                ink.setFill()
                UIBezierPath(roundedRect: label.insetBy(dx: -6, dy: -2), cornerRadius: 8).fill()
                text.draw(in: label, withAttributes: style)
            }
        }
    }
}
