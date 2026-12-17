import Foundation

extension Check {
    @MainActor
    static func checkPlaybackSpeeds(store: TownStore, river: Data) async throws {
        let start = ContinuousClock.now
        for (speed, ticks) in [(Playback.Speed.normal, 20), (.fast, 40), (.fastest, 80)] {
            var clock = Playback(start: start, speed: speed)
            let step = Duration.seconds(1) / ticks
            for index in 1...ticks {
                let due = start + step * index
                precondition(clock.deadline == due)
                precondition(clock.steps(at: due, tick: UInt64(index - 1)) == 1)
            }
            precondition(Playback.blend(at: start + step / 2, until: start + step, speed: speed) == 0.5)
            let late = start + .seconds(60)
            precondition(clock.steps(at: late, tick: 0) == 3)
            precondition(clock.deadline == late + step)
        }

        // Halfway through a normal tick, half a fast tick remains.
        var clock = Playback(start: start)
        clock.changeSpeed(to: .fast, at: start + .milliseconds(25))
        precondition(clock.deadline == start + .microseconds(37_500))
        clock.changeSpeed(to: .normal, at: start + .milliseconds(25))
        precondition(clock.deadline == start + .milliseconds(50))

        let town = try store.add(river)
        _ = town.game.advance(steps: 99)
        try store.save(town)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        precondition(!session.playing && session.speed == .normal)
        // Tapping the speed while paused starts play. Each tap advances one speed.
        for expected in [Playback.Speed.fast, .fastest, .normal] {
            session.play(at: session.speed.next)
            precondition(session.playing && session.speed == expected)
        }

        var wakes = 0
        var firstFastest = start
        await session.play { deadline in
            wakes += 1
            switch wakes {
            case 1:
                // A late wake for the old speed must not run a batch.
                session.play(at: .fastest)
                return deadline + .seconds(1)
            case 2:
                precondition(session.status?.tick == 99 && session.speed == .fastest)
                firstFastest = deadline
                return deadline + .milliseconds(25)
            case 3:
                precondition(session.status?.tick == 100 && session.saved)
                let saved = try? store.resume()
                precondition(saved?.game.advance(steps: 0).tick == 100)
                precondition(deadline == firstFastest + .microseconds(12_500))
                return firstFastest + .milliseconds(25)
            default:
                precondition(session.status?.tick == 102 && !session.saved)
                precondition(session.trafficDeadline == deadline)
                precondition(session.trafficBlend(at: deadline - .microseconds(6_250)) == 0.5)
                session.playing = false
                session.save()
                return deadline + .seconds(60)
            }
        }
        await session.waitForInput()
        precondition(wakes == 4 && session.saved && session.trafficDeadline == nil)
        _ = town.game.advance(steps: 3)
        let saved = try store.resume()!
        precondition(saved.game.save() == town.game.save())

        // Browsing keeps the chosen state. Check real ticks as well as the button.
        session.toggleMenu()
        session.toggleMenu()
        precondition(!session.playing)
        session.play(at: .fast)
        session.toggleMenu()
        precondition(session.playing)
        session.play(at: .fastest)
        precondition(session.speed == .fastest)
        await session.play { deadline in
            if session.status?.tick == 102 { return deadline }
            precondition(session.status?.tick == 103)
            session.toggleMenu()
            precondition(session.playing)
            session.street()
            return deadline
        }
        precondition(session.drawing && !session.playing && session.trafficDeadline == nil)
        session.buildings(.move)
        precondition(!session.playing)
        session.stopDrawing()
        precondition(session.playing && session.speed == .fastest)
        session.planningAreas = true
        precondition(!session.playing)
        session.planningAreas = false
        precondition(session.playing)
        session.junctions()
        session.playing = false // Leaving the app during an edit cancels the resume.
        session.stopDrawing()
        precondition(!session.playing)
        session.street()
        session.stopDrawing()
        precondition(!session.playing)

        // Resume at the selected speed without counting the time away.
        session.playing = true
        precondition(session.speed == .fastest)
        await session.play { deadline in
            if session.status?.tick == 103 { return deadline + .microseconds(12_500) }
            precondition(session.status?.tick == 105)
            session.street()
            return deadline
        }
        session.play(at: .fast)
        precondition(!session.playing && session.drawing)
        await session.waitForInput()
    }
}
