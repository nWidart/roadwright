import Foundation

extension ResidentLetter {
    var pin: CGPoint { CGPoint(x: Double(x), y: Double(y)) }
    var home: CGPoint { CGPoint(x: Double(homeX), y: Double(homeY)) }

    var guidance: String {
        if !help.isEmpty { return help }
        if !hasStretch { return "The usual route is broken. The pin marks home for now." }
        return atDrive ? "The wait starts here, pulling out of the driveway."
            : "The pin marks the slowest part of the drive."
    }
}

extension LetterThanks {
    var home: CGPoint { CGPoint(x: Double(homeX), y: Double(homeY)) }
}

enum LetterMark {
    case envelope(ResidentLetter)
    case heart(LetterThanks)

    var point: CGPoint {
        switch self {
        case .envelope(let letter): letter.pin
        case .heart(let heart): heart.home
        }
    }

    func tip(camera: Camera, center: CGPoint) -> CGPoint {
        CGPoint(x: center.x + (point.x - camera.x) * camera.zoom,
                y: center.y + (point.y - camera.y) * camera.zoom)
    }
}

struct Letters {
    private(set) var open: [ResidentLetter] = []
    private(set) var thanks: [LetterThanks] = []
    // Keep the payout visible briefly, even if the player pauses.
    private(set) var fresh: [UInt64: ContinuousClock.Instant] = [:]
    var lastWriter: String?
    var reading: LetterThanks?

    mutating func receive(_ mail: ResidentMail, since tick: UInt64?) {
        if tick == nil { self = Letters() }
        open = mail.open
        thanks = mail.thanks
        if let reading, !thanks.contains(where: { $0.at == reading.at && $0.said == reading.said }) {
            self.reading = nil
        }
        fresh = fresh.filter { $0.value > .now }
        if let tick {
            for heart in thanks where heart.at > tick && heart.paid > 0 {
                fresh[heart.at] = .now + .milliseconds(3200)
            }
        }
    }

    var next: ResidentLetter? {
        guard let i = open.firstIndex(where: { $0.writer == lastWriter }) else { return open.first }
        return open[(i + 1) % open.count]
    }

    var marks: [LetterMark] { open.map(LetterMark.envelope) + thanks.map(LetterMark.heart) }

    // Only called for a completed play-mode tap. Match drawing order and
    // use a finger-sized target in points, independent of map zoom.
    func hit(_ tap: CGPoint, camera: Camera, center: CGPoint) -> LetterMark? {
        hit(tap) { mark in
            CGPoint(x: center.x + (mark.x - camera.x) * camera.zoom,
                    y: center.y + (mark.y - camera.y) * camera.zoom)
        }
    }

    func hit(_ tap: CGPoint, project: (CGPoint) -> CGPoint) -> LetterMark? {
        marks.reversed().first { mark in
            let tip = project(mark.point)
            return abs(tap.x - tip.x) <= 22 && (tip.y - 44...tip.y + 2).contains(tap.y)
        }
    }
}

extension Session {
    func receiveLetters(_ mail: ResidentMail) {
        letters.receive(mail, since: loading ? nil : status?.tick)
        if let writer = inspector.letterWriter, !mail.open.contains(where: { $0.writer == writer }) {
            dismissInspection()
        }
    }

    var selectedLetter: ResidentLetter? {
        guard let writer = inspector.detail?.frame.writer else { return nil }
        return letters.open.first { $0.writer == writer }
    }

    func nextLetter() {
        if let next = letters.next { readMark(.envelope(next)) }
    }

    func readMark(_ mark: LetterMark) {
        guard !loading, bar == .play || bar == .menu else { return }
        if bar == .menu { toggleMenu() }
        focusInspection(mark.point)
        switch mark {
        case .envelope(let letter):
            inspect(.entity(id: letter.writer))
            inspector.letterWriter = letter.writer
        case .heart(let heart):
            dismissInspection()
            letters.reading = heart
            cue(.look)
        }
    }

    func showLetterHome(_ letter: ResidentLetter) {
        focusInspection(letter.home)
        inspect(.map(x: letter.homeX, y: letter.homeY, reach: 1))
        inspector.expanded = true
        inspector.people = true
    }
}
