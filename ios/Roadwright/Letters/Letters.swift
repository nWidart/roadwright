import Foundation

extension ResidentLetter {
    var pin: CGPoint { CGPoint(x: Double(x), y: Double(y)) }
    var home: CGPoint { CGPoint(x: Double(homeX), y: Double(homeY)) }

    var guidance: String {
        if !help.isEmpty { return help }
        if !hasStretch { return "The usual route is broken. The pin marks home for now." }
        return pinNote
    }

    // The count, then the rule behind it.
    var count: String { progress.range(of: ". ").map { progress[..<$0.lowerBound] + "." } ?? progress }
    var rule: String { progress.range(of: ". ").map { String(progress[$0.upperBound...]) } ?? "" }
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

    // What is new makes a sound. The letters of a town that just opened do not.
    @discardableResult
    mutating func receive(_ mail: ResidentMail, since tick: UInt64?) -> [GameCue] {
        let written = Set(open.map(\.writer)), said = Set(thanks.map(\.said))
        var news = [GameCue]()
        if tick != nil {
            if !mail.open.allSatisfy({ written.contains($0.writer) }) { news.append(.letter) }
            if !mail.thanks.allSatisfy({ said.contains($0.said) }) { news.append(.thanks) }
        } else {
            self = Letters()
        }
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
        return news
    }

    var next: ResidentLetter? {
        guard let i = open.firstIndex(where: { $0.writer == lastWriter }) else { return open.first }
        return open[(i + 1) % open.count]
    }

    var marks: [LetterMark] { open.map(LetterMark.envelope) + thanks.map(LetterMark.heart) }

    // Only called for a completed play-mode tap. Match drawing order and
    // use a finger-sized target in points, independent of map zoom.
    func hit(_ tap: CGPoint, camera: Camera, center: CGPoint) -> LetterMark? {
        hit(tap) { $0.tip(camera: camera, center: center) }
    }

    func hit(_ tap: CGPoint, project: (LetterMark) -> CGPoint) -> LetterMark? {
        marks.reversed().first { mark in
            let tip = project(mark)
            return abs(tap.x - tip.x) <= 22 && (tip.y - 44...tip.y + 2).contains(tap.y)
        }
    }
}

extension Session {
    func receiveLetters(_ mail: ResidentMail) {
        letters.receive(mail, since: loading ? nil : status?.tick).forEach(cue)
        if let writer = inspector.letterWriter, !mail.open.contains(where: { $0.writer == writer }) {
            dismissInspection()
        }
    }

    var selectedLetter: ResidentLetter? {
        guard let writer = inspector.detail?.frame.writer else { return nil }
        return letters.open.first { $0.writer == writer }
    }

    // That letter, if the card opened from its pin. The card is about the
    // letter then, and not about its writer.
    var pickedLetter: ResidentLetter? { selectedLetter.flatMap { $0.writer == inspector.letterWriter ? $0 : nil } }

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
