import Foundation

extension Check {
    @MainActor
    static func checkPlayback(store: TownStore) async throws {
        let start = ContinuousClock.now
        var playback = Playback(start: start)
        precondition(playback.steps(at: start + .milliseconds(99), tick: 0) == 0)
        precondition(playback.steps(at: start + .milliseconds(125), tick: 0) == 1)
        precondition(playback.deadline == start + .milliseconds(200))
        precondition(playback.steps(at: start + .milliseconds(350), tick: 1) == 2)
        precondition(playback.deadline == start + .milliseconds(400))
        let late = start + .seconds(30)
        precondition(playback.steps(at: late, tick: 3) == 3)
        precondition(playback.steps(at: late, tick: 6) == 0)
        precondition(playback.deadline == late + .milliseconds(100))

        // Start just before an autosave, with traffic on the new bridge.
        let reference = try store.resume()!
        _ = reference.game.advance(steps: 99)
        try store.save(reference)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        precondition(session.status?.tick == 99)
        session.playing = true
        var wakes = 0
        await session.play { deadline in
            wakes += 1
            switch wakes {
            case 1:
                return deadline + .milliseconds(250)
            case 2:
                // The batch must stop at 100 and save before taking the other two steps.
                precondition(session.status?.tick == 100 && session.saved)
                _ = reference.game.advance(steps: 1)
                let saved = try? store.resume()
                precondition(saved?.game.save() == reference.game.save())
                return deadline + .milliseconds(150)
            default:
                precondition(session.status?.tick == 102 && !session.saved)
                let frame = reference.game.advance(steps: 2)
                precondition(frame.vehicles > 0 && session.status?.positions == frame.positions)
                precondition(session.status?.clock == frame.clock)
                // The scene becoming inactive stops play and queues a final save.
                session.playing = false
                session.save()
                return deadline + .seconds(60)
            }
        }
        await session.waitForInput()
        let resumed = try store.resume()!
        precondition(wakes == 3 && session.saved && session.status?.tick == 102)
        precondition(resumed.game.save() == reference.game.save())

        // SwiftUI can see two taps as one update. A wake from before the
        // pause must not advance the new run, even if it arrives late.
        session.playing = true
        var restarted = false
        await session.play { deadline in
            if !restarted {
                session.playing = false
                session.playing = true
                restarted = true
                return deadline + .seconds(60)
            }
            precondition(session.status?.tick == 102)
            session.street()
            return deadline
        }
        await session.waitForInput()
        precondition(restarted && session.drawing && session.status?.tick == 102)
        session.stopDrawing()
        await session.waitForInput()

        // A cancelled view task must not advance the town after waking.
        session.playing = true
        await Task {
            await session.play { deadline in
                withUnsafeCurrentTask { $0?.cancel() }
                return deadline
            }
        }.value
        precondition(session.status?.tick == 102)
        precondition(session.error == nil)
    }
}
