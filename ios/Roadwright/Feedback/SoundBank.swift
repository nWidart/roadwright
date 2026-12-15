import AVFoundation

// Decode the short recordings once. The longer music and ambience play
// from files, so they do not fill memory on a large map.
struct SoundBank {
    struct Layer: Decodable {
        let files: [String]
        let gain: Float
        let rate: Float?
        let delay: Double?
        let layers: [Layer]?
    }

    private struct Manifest: Decodable {
        let songs: [String]
        let effects: [String: Layer]
    }

    let folder: URL
    let songs: [String]
    let effects: [String: Layer]
    private(set) var samples: [String: AVAudioPCMBuffer] = [:]

    init(folder: URL) throws {
        self.folder = folder
        let data = try Data(contentsOf: folder.appendingPathComponent("bank.json"))
        let bank = try JSONDecoder().decode(Manifest.self, from: data)
        songs = bank.songs
        effects = bank.effects
        for sound in effects.values {
            for layer in [sound] + (sound.layers ?? []) {
                for name in layer.files where samples[name] == nil {
                    let file = try AVAudioFile(forReading: folder.appendingPathComponent(name + ".mp3"))
                    guard file.processingFormat.sampleRate == 44100, file.processingFormat.channelCount == 1,
                        let buffer = AVAudioPCMBuffer(pcmFormat: file.processingFormat,
                            frameCapacity: AVAudioFrameCount(file.length)) else { throw CocoaError(.fileReadCorruptFile) }
                    try file.read(into: buffer)
                    samples[name] = buffer
                }
            }
        }
    }
}

final class EffectsPlayer {
    let engine = AVAudioEngine()
    private let bank: SoundBank
    private var voices: [(AVAudioPlayerNode, AVAudioUnitVarispeed)] = []
    private var index = 0
    private var last: [GameCue: String] = [:]

    init(bank: SoundBank) throws {
        self.bank = bank
        let format = AVAudioFormat(standardFormatWithSampleRate: 44100, channels: 1)!
        // A road uses three voices. Bound the total even during rapid edits.
        for _ in 0..<10 {
            let voice = AVAudioPlayerNode()
            let pitch = AVAudioUnitVarispeed()
            engine.attach(voice)
            engine.attach(pitch)
            try connect(voice, to: pitch, format: format)
            try connect(pitch, to: engine.mainMixerNode, format: format)
            voices.append((voice, pitch))
        }
    }

    private func connect(_ from: AVAudioNode, to: AVAudioNode, format: AVAudioFormat) throws {
        #if compiler(>=6.4)
        if #available(iOS 27, macOS 27, *) {
            try engine.connectNode(from, to: to, format: format)
            return
        }
        #endif
        engine.connect(from, to: to, format: format)
    }

    func stop() {
        for (voice, _) in voices { voice.stop() }
        engine.pause()
    }

    func play(_ cue: GameCue) {
        guard engine.isRunning, engine.mainMixerNode.outputVolume > 0, let sound = bank.effects[cue.rawValue] else { return }
        let variation = Float.random(in: 0.95...1.05)
        for (i, layer) in ([sound] + (sound.layers ?? [])).enumerated() {
            let choices = layer.files.filter { $0 != last[cue] }
            guard let name = choices.randomElement() ?? layer.files.first,
                let buffer = bank.samples[name] else { continue }
            if i == 0 { last[cue] = name }
            let (voice, pitch) = voices[index]
            index = (index + 1) % voices.count
            voice.stop()
            pitch.rate = variation * (layer.rate ?? 1)
            voice.volume = layer.gain
            let time = layer.delay.map { AVAudioTime(sampleTime: AVAudioFramePosition($0 * 44100), atRate: 44100) }
            voice.scheduleBuffer(buffer, at: time)
            #if compiler(>=6.4)
            if #available(iOS 27, macOS 27, *) {
                try? voice.playAudio()
                continue
            }
            #endif
            voice.play()
        }
    }
}
