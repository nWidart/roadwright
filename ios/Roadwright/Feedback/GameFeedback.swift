import AVFoundation
import SwiftUI

@MainActor
final class GameFeedback: ObservableObject {
    private static let key = "gameFeedback"
    @Published var mix: SoundMix {
        didSet {
            UserDefaults.standard.set(try? JSONEncoder().encode(mix), forKey: Self.key)
            applyMix(changeSong: mix.frequency != oldValue.frequency || oldValue.music == 0)
        }
    }
    private var gate = CueGate()
    private var effects: EffectsPlayer?
    private var atmosphere: Atmosphere?
    private var active = false
    private var interrupted = false
    private var running = false
    private let selection = UISelectionFeedbackGenerator()
    private let impact = UIImpactFeedbackGenerator(style: .medium)
    private let notification = UINotificationFeedbackGenerator()

    init() {
        let data = UserDefaults.standard.data(forKey: Self.key) ?? Data()
        mix = (try? JSONDecoder().decode(SoundMix.self, from: data)) ?? SoundMix()
    }

    func load() async {
        guard effects == nil, let folder = Bundle.main.resourceURL?.appendingPathComponent("Audio") else { return }
        do {
            let bank = try await Task.detached { try SoundBank(folder: folder) }.value
            guard !Task.isCancelled else { return }
            effects = try EffectsPlayer(bank: bank)
            atmosphere = Atmosphere(bank: bank)
            applyMix()
        } catch { print("Cannot load game sounds: \(error)") }
    }

    func setActive(_ value: Bool) {
        active = value
        applyMix()
    }

    func interruption(_ message: Notification) {
        guard let raw = message.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt else { return }
        interrupted = raw == AVAudioSession.InterruptionType.began.rawValue
        applyMix()
    }

    private func applyMix(changeSong: Bool = false) {
        guard let effects else { return }
        let audio = AVAudioSession.sharedInstance()
        guard active && !interrupted && mix.volume > 0 else {
            if running {
                effects.stop()
                atmosphere?.pause()
                if !interrupted { try? audio.setActive(false) }
                running = false
            }
            return
        }
        if !running {
            do {
                try audio.setCategory(.ambient)
                try audio.setActive(true)
                try effects.engine.start()
                running = true
            } catch {
                print("Cannot start game audio: \(error)")
                return
            }
        }
        effects.engine.mainMixerNode.outputVolume = mix.volume * mix.effects
        atmosphere?.updateMix(mix, changeSong: changeSong)
    }

    func update(_ session: Session, size: CGSize) {
        if running && effects?.engine.isRunning == false {
            running = false
            applyMix()
        }
        if running { atmosphere?.update(session, size: size, mix: mix) }
    }

    func play(_ cue: GameCue) {
        guard active && !interrupted, gate.accept(cue, at: ProcessInfo.processInfo.systemUptime) else { return }
        if running { effects?.play(cue) }
        guard mix.haptics else { return }
        switch cue {
        case .tick, .choose, .sign, .undo, .look: selection.selectionChanged()
        case .roadStart: impact.impactOccurred(intensity: 0.35)
        case .place, .roadBuilt, .upgrade, .demolish: impact.impactOccurred()
        case .refused: notification.notificationOccurred(.warning)
        case .unlock: notification.notificationOccurred(.success)
        default: break
        }
    }
}

// Use the scene lifecycle, not the simulation clock. Loading a town, changing
// speed or opening a catalogue must not restart the music.
struct FeedbackLifecycle: ViewModifier {
    let session: Session
    let feedback: GameFeedback
    @Environment(\.scenePhase) private var phase

    func body(content: Content) -> some View {
        content
            .onAppear { session.cue = feedback.play }
            .onChange(of: phase, initial: true) { _, value in feedback.setActive(value == .active) }
            .onDisappear { feedback.setActive(false) }
            .onReceive(NotificationCenter.default.publisher(for: AVAudioSession.interruptionNotification)) {
                feedback.interruption($0)
            }
            .background {
                GeometryReader { proxy in
                    Color.clear.task(id: phase) {
                        guard phase == .active, GameAudio.enabled else { return }
                        await feedback.load()
                        while !Task.isCancelled {
                            feedback.update(session, size: proxy.size)
                            try? await Task.sleep(for: .milliseconds(500))
                        }
                    }
                }
            }
    }
}
