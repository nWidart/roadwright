import AVFoundation

extension Check {
    @MainActor
    static func checkFeedback(store: TownStore, river: Data) async throws {
        precondition(!GameAudio.allowsPlayback(simulator: true, environment: [:]))
        precondition(GameAudio.allowsPlayback(simulator: false, environment: [:]))
        precondition(GameAudio.allowsPlayback(simulator: true, environment: ["ROADWRIGHT_AUDIO": "1"]))
        precondition(!GameAudio.allowsPlayback(simulator: false, environment: ["ROADWRIGHT_AUDIO": "0"]))
        precondition(!GameAudio.allowsPlayback(simulator: false, environment: [
            "XCTestConfigurationFilePath": "Roadwright.xctestconfiguration", "ROADWRIGHT_AUDIO": "1"
        ]))

        let folder = URL(fileURLWithPath: "target/mobile/Audio")
        let bank = try SoundBank(folder: folder)
        for cue in GameCue.allCases {
            let sound = bank.effects[cue.rawValue]!
            for layer in [sound] + (sound.layers ?? []) {
                precondition(!layer.files.isEmpty)
                for name in layer.files { precondition(bank.samples[name]!.frameLength > 0) }
            }
        }
        precondition(bank.songs.count == 6)
        for name in bank.songs + ["wind.wav", "river.wav", "traffic.wav", "car.wav", "birds.wav", "night.wav"]
            + [StreetSound.door, .steps, .mill].flatMap({ sound in StreetSound.takes.map(sound.file) }) {
            let file = try AVAudioFile(forReading: folder.appendingPathComponent(name))
            let pcm = AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: 8192)!
            var peak: Float = 0
            while file.framePosition < file.length {
                try file.read(into: pcm)
                if pcm.frameLength == 0 { break }
                for sample in UnsafeBufferPointer(start: pcm.floatChannelData![0], count: Int(pcm.frameLength)) {
                    peak = max(peak, abs(sample))
                }
            }
            precondition(peak > 0.0001 && peak < 1, name)
        }

        // Render into memory, never the Mac speakers. A valid file alone
        // does not prove that the mixer routes an impact to the output.
        let effects = try EffectsPlayer(bank: bank)
        let engine = effects.engine
        let format = AVAudioFormat(standardFormatWithSampleRate: 44100, channels: 2)!
        try engine.enableManualRenderingMode(.offline, format: format, maximumFrameCount: 4096)
        try engine.start()
        let output = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 4096)!
        func peak() throws -> Float {
            var loudest: Float = 0
            for _ in 0..<18 {
                let status = try engine.renderOffline(4096, to: output)
                precondition(status == .success)
                let samples = UnsafeBufferPointer(start: output.floatChannelData![0], count: Int(output.frameLength))
                for sample in samples { loudest = max(loudest, abs(sample)) }
            }
            return loudest
        }
        effects.play(.roadBuilt)
        let built = try peak()
        precondition(built > 0.01 && built < 1)
        engine.mainMixerNode.outputVolume = 0
        effects.play(.place)
        let muted = try peak()
        precondition(muted == 0)
        effects.stop()
        engine.stop()
        engine.disableManualRenderingMode()

        var mix = SoundMix()
        mix.muted = true
        precondition(mix.canPreview)
        mix.haptics = false
        precondition(!mix.canPreview)
        mix.muted = false
        precondition(mix.canPreview)
        mix.effects = 0
        precondition(!mix.canPreview)
        mix.effects = 1
        mix.master = 0
        precondition(!mix.canPreview)
        mix.haptics = true
        precondition(mix.canPreview)
        let stored = try JSONEncoder().encode(mix)
        let restored = try JSONDecoder().decode(SoundMix.self, from: stored)
        precondition(restored == mix)

        var gate = CueGate()
        precondition(gate.accept(.tick, at: 1))
        precondition(!gate.accept(.tick, at: 1.05))
        precondition(gate.accept(.roadBuilt, at: 1.06))
        precondition(gate.accept(.tick, at: 1.3))
        // The bell of a new home, higher and louder, and a softer chime.
        precondition(bank.effects["letter"]!.rate == 1.5 && abs(bank.effects["letter"]!.gain - 0.15) < 0.001)
        precondition(abs(bank.effects["thanks"]!.gain - 0.192) < 0.001)
        precondition(StreetEar.listens(zoom: 2, hour: 7, luck: 0.39))
        for (zoom, hour, luck) in [(1.9, 12, 0.0), (2, 6, 0), (2, 21, 0), (2, 12, 0.4)] {
            precondition(!StreetEar.listens(zoom: zoom, hour: hour, luck: luck))
        }
        var ear = StreetEar()
        precondition(ear.accept(.door, at: 0) && !ear.accept(.door, at: 179))
        precondition(ear.accept(.steps, at: 1) && ear.accept(.door, at: 180))
        var history = MusicHistory()
        for song in bank.songs {
            precondition(history.available(bank.songs, at: 100, occasional: true).contains(song))
            history.record(song, at: 100)
        }
        precondition(history.available(bank.songs, at: 500, occasional: true).isEmpty)
        let next = history.available(bank.songs, at: 1901, occasional: true)
        precondition(next.count == 4 && !next.contains(bank.songs.last!))

        _ = try store.add(river)
        let session = Session(store: store)
        var heard: [GameCue] = []
        session.cue = { heard.append($0) }
        session.load(.resume)
        await session.waitForInput()
        precondition(heard.isEmpty)
        // A sound that waited is dropped after a pause or in another town.
        precondition(session.playingTown == nil)
        session.playing = true
        let town = session.playingTown
        precondition(town != nil && town == session.playingTown)
        session.load(.new(.classic(.hamlet), name: ""))
        await session.waitForInput()
        session.playing = true
        precondition(session.playingTown != nil && session.playingTown != town)
        session.load(.slot(session.slots[1].id))
        await session.waitForInput()
        precondition(!session.playing)
        session.street()
        heard.removeAll()
        let start = Stroke(CGPoint(x: 130, y: 400), zoom: 1)
        session.touch(start, ended: true)
        await session.waitForInput()
        precondition(heard == [.roadStart])
        var drag = start
        for x in [323, 369, 370, 371] {
            drag.move(CGPoint(x: x, y: 400))
            session.touch(drag, ended: false)
            await session.waitForInput()
        }
        precondition(heard == [.roadStart, .tick])
        session.cancelTouch()
        await session.waitForInput()
        precondition(heard.last == .tick && !session.canUndo)
        session.touch(Stroke(CGPoint(x: 370, y: 400), zoom: 1), ended: true)
        await session.waitForInput()
        precondition(heard == [.roadStart, .tick, .roadBuilt])
        session.undo()
        await session.waitForInput()
        precondition(heard.last == .undo)
        session.clearStart()
        session.touch(Stroke(CGPoint(x: 250, y: 400), zoom: 1), ended: true)
        await session.waitForInput()
        precondition(heard.last == .refused)
    }
}
