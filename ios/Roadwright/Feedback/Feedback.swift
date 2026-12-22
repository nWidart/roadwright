import Foundation

// Keep test runs silent without changing the player's saved sound settings.
enum GameAudio {
    #if targetEnvironment(simulator)
    private static let simulator = true
    #else
    private static let simulator = false
    #endif
    static let enabled = allowsPlayback(simulator: simulator, environment: ProcessInfo.processInfo.environment)

    static func allowsPlayback(simulator: Bool, environment: [String: String]) -> Bool {
        guard environment["XCTestConfigurationFilePath"] == nil else { return false }
        let audio = environment["ROADWRIGHT_AUDIO"]
        return simulator ? audio == "1" : audio != "0"
    }
}

// The session reports accepted actions. It never owns a speaker or a timer.
enum GameCue: String, CaseIterable {
    case tool, choose, tick, roadStart, roadBuilt, refused, upgrade, place, demolish
    case sign, look, close, pause, undo, grow, unlock, letter, thanks
}

struct CueGate {
    private var last: [GameCue: TimeInterval] = [:]

    mutating func accept(_ cue: GameCue, at now: TimeInterval) -> Bool {
        let gap: TimeInterval = switch cue {
        case .tick: 0.18
        case .refused: 0.35
        case .grow: 4
        case .letter: 0.4
        case .unlock, .thanks: 0.5
        default: 0.06
        }
        guard now - (last[cue] ?? -.infinity) >= gap else { return false }
        last[cue] = now
        return true
    }
}

// One door, one pair of feet or one mill, near the middle of a close view.
struct StreetEar {
    private var last: [StreetSound: TimeInterval] = [:]

    static func listens(zoom: Double, hour: Int, luck: Double) -> Bool {
        zoom >= 2 && (7..<21).contains(hour) && luck < 0.4
    }

    // Three minutes pass before the same voice returns.
    mutating func accept(_ sound: StreetSound, at now: TimeInterval) -> Bool {
        guard now - (last[sound] ?? -.infinity) >= 180 else { return false }
        last[sound] = now
        return true
    }
}

extension StreetSound {
    static let takes = 1...3

    func file(_ take: Int) -> String {
        let name = switch self {
        case .door: "door"
        case .steps: "steps"
        case .mill: "mill"
        }
        return "\(name)\(take).wav"
    }
}

struct SoundMix: Codable, Equatable {
    var muted = false
    var master: Float = 0.8
    var effects: Float = 0.7
    var music: Float = 0.25
    var environment: Float = 0.35
    var frequency = Frequency.occasional
    var haptics = true

    enum Frequency: String, Codable, CaseIterable {
        case off, occasional, regular, continuous

        var rest: TimeInterval {
            switch self {
            case .occasional: .random(in: 180...360)
            case .regular: .random(in: 60...150)
            case .continuous: 0
            case .off: .infinity
            }
        }
    }

    var volume: Float { muted ? 0 : master }
    var canPreview: Bool { haptics || (volume > 0 && effects > 0) }
}

// Keep recent choices across towns and relaunches. Game speed never changes
// how much real time passes between pieces.
struct MusicHistory: Codable {
    private var round: [String] = []
    private var recent: [String] = []
    private var played: [String: TimeInterval] = [:]

    mutating func available(_ songs: [String], at now: TimeInterval, occasional: Bool) -> [String] {
        if songs.allSatisfy(round.contains) { round.removeAll() }
        let ready = songs.filter { song in
            guard !round.contains(song) else { return false }
            guard occasional, let last = played[song] else { return true }
            return now < last || now - last >= 1800
        }
        let older = ready.filter { !recent.contains($0) }
        return older.isEmpty ? ready : older
    }

    mutating func record(_ song: String, at now: TimeInterval) {
        round.append(song)
        recent = Array((recent + [song]).suffix(2))
        played[song] = now
    }
}
