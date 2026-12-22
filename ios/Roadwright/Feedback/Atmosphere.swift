import AVFoundation

// The camera and town change much faster than the soundscape. Sample them
// twice a second and fade between levels, even at 8× playback.
@MainActor
final class Atmosphere {
    private let bank: SoundBank
    private var music: AVAudioPlayer?
    private var resumeTrack = false
    private var detail: AVAudioPlayer?
    private var listening: Task<Void, Never>?
    private var ear = StreetEar()
    private var loops: [String: AVAudioPlayer] = [:]
    private var history: MusicHistory
    private var nextMusic = Date.now.addingTimeInterval(.random(in: 30...75))
    private var nextDetail = Date.now.addingTimeInterval(.random(in: 8...20))
    private static let key = "musicHistory"

    init(bank: SoundBank) {
        self.bank = bank
        let data = UserDefaults.standard.data(forKey: Self.key) ?? Data()
        history = (try? JSONDecoder().decode(MusicHistory.self, from: data)) ?? MusicHistory()
    }

    private func player(_ file: String) -> AVAudioPlayer? {
        try? AVAudioPlayer(contentsOf: bank.folder.appendingPathComponent(file))
    }

    func pause() {
        for loop in loops.values { loop.pause() }
        listening?.cancel()
        detail?.stop()
        detail = nil
        if music?.isPlaying == true {
            resumeTrack = true
            music?.pause()
        }
    }

    func updateMix(_ mix: SoundMix, changeSong: Bool = false) {
        if mix.frequency == .off || mix.music == 0 {
            resumeTrack = false
            music?.stop()
            music = nil
        } else if changeSong {
            nextMusic = .now
        }
        music?.volume = mix.volume * mix.music
        detail?.volume = mix.volume * mix.environment
        if mix.environment == 0 {
            for loop in loops.values { loop.pause() }
        }
    }

    private func soundtrack(_ mix: SoundMix) {
        guard mix.frequency != .off, mix.music > 0 else { return }
        if let track = music {
            if track.isPlaying { return }
            if resumeTrack {
                resumeTrack = false
                track.play()
                return
            }
            music = nil
            nextMusic = Date.now.addingTimeInterval(mix.frequency.rest)
        }
        guard Date.now >= nextMusic else { return }
        let now = Date.now.timeIntervalSince1970
        let options = history.available(bank.songs, at: now, occasional: mix.frequency == .occasional)
        guard let song = options.randomElement(), let track = player(song) else { return }
        track.volume = mix.volume * mix.music
        guard track.play() else { return }
        music = track
        history.record(song, at: now)
        UserDefaults.standard.set(try? JSONEncoder().encode(history), forKey: Self.key)
    }

    private func loop(_ name: String, _ gain: Float) {
        guard let sound = loops[name] ?? player(name + ".wav") else { return }
        if !sound.isPlaying {
            sound.numberOfLoops = -1
            sound.volume = 0
            sound.play()
            loops[name] = sound
        }
        if sound.volume != gain { sound.setVolume(gain, fadeDuration: 0.45) }
    }

    func update(_ session: Session, size: CGSize, mix: SoundMix) {
        guard let map = session.map, let status = session.status else { return }
        soundtrack(mix)
        let level = mix.volume * mix.environment
        guard level > 0 else { return }
        let tiles = map.snapshot.tiles
        let camera = session.camera
        let point = CGPoint(x: camera?.x ?? Double(tiles[1]), y: camera?.y ?? Double(tiles[2]))
        let zoom = max(0.03, camera?.zoom ?? min(size.width, size.height) / Double(tiles[3]))
        let view = CGRect(x: point.x - size.width / zoom / 2, y: point.y - size.height / zoom / 2,
                          width: size.width / zoom, height: size.height / zoom)
        let nearWater = map.terrain.contains { kind, width, path in
            guard kind == 0 || kind == 2 else { return false }
            if kind == 0 && path.contains(point) { return true }
            return path.copy(strokingWithWidth: width + 180, lineCap: .round, lineJoin: .round,
                             miterLimit: 1).contains(point)
        }
        var moving = 0
        if session.playing {
            for i in stride(from: 0, to: status.positions.count, by: VehiclePose.stride) {
                let p = status.positions.point(i)
                if view.contains(p) && p != status.motion.point(i) { moving += 1 }
                if moving == 16 { break }
            }
        }
        loop("wind", level * 0.8)
        loop("river", nearWater ? level * (zoom > 1 ? 1 : 0.65) : 0)
        loop("traffic", level * sqrt(Float(moving) / Float(moving + 4)))
        guard Date.now >= nextDetail else { return }
        nextDetail = Date.now.addingTimeInterval(.random(in: 40...95))
        guard session.playing, zoom >= 0.4 else { return }
        let hour = session.hour
        var other: String?
        if moving > 0 && zoom >= 1 {
            other = "car.wav"
        } else if moving == 0 {
            other = hour < 6 || hour >= 19 ? "night.wav" : "birds.wav"
        }
        guard StreetEar.listens(zoom: zoom, hour: hour, luck: .random(in: 0..<1)) else {
            if let other { play(other, level) }
            return
        }
        listening?.cancel()
        let town = session.playingTown
        listening = Task { [weak self] in
            let voice = await session.streetVoice(view)
            guard let self, !Task.isCancelled, session.playingTown == town else { return }
            if let voice, ear.accept(voice.sound, at: ProcessInfo.processInfo.systemUptime),
               let take = StreetSound.takes.randomElement() {
                play(voice.sound.file(take), level, pan: voice.pan)
            } else if let other {
                play(other, level)
            }
        }
    }

    private func play(_ file: String, _ level: Float, pan: Float = 0) {
        detail = player(file)
        detail?.volume = level
        detail?.pan = pan
        detail?.play()
    }
}
