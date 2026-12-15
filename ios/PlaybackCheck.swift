import Foundation

extension Check {
    @MainActor
    static func checkPlayback(store: TownStore) async throws {
        let start = ContinuousClock.now
        var playback = Playback(start: start)
        precondition(playback.steps(at: start + .milliseconds(49), tick: 0) == 0)
        precondition(playback.steps(at: start + .milliseconds(62), tick: 0) == 1)
        precondition(playback.deadline == start + .milliseconds(100))
        precondition(playback.steps(at: start + .milliseconds(175), tick: 1) == 2)
        precondition(playback.deadline == start + .milliseconds(200))
        let late = start + .seconds(30)
        precondition(playback.steps(at: late, tick: 3) == 3)
        precondition(playback.steps(at: late, tick: 6) == 0)
        precondition(playback.deadline == late + .milliseconds(50))
        var normal = Playback(start: start)
        for tick in 1...20 {
            let time = start + .milliseconds(tick * 50)
            precondition(normal.steps(at: time, tick: UInt64(tick - 1)) == 1)
        }
        checkMotion()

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
                return deadline + .milliseconds(125)
            case 2:
                // The batch must stop at 100 and save before taking the other two steps.
                precondition(session.status?.tick == 100 && session.saved)
                _ = reference.game.advance(steps: 1)
                let saved = try? store.resume()
                precondition(saved?.game.save() == reference.game.save())
                return deadline + .milliseconds(75)
            default:
                precondition(session.status?.tick == 102 && !session.saved)
                let previous = reference.game.advance(steps: 1)
                let frame = reference.game.advance(steps: 1)
                precondition(frame.vehicles > 0 && session.status?.positions == frame.positions)
                precondition(session.status?.clock == frame.clock)
                precondition(session.trafficDeadline == deadline)
                precondition(frame.motion == session.status?.motion)
                precondition(frame.motion.count == frame.positions.count)
                precondition(frame.motion.point(0) == previous.positions.point(0))
                // At 60 Hz the display samples the last 50 ms step three times.
                // The two in-between positions must advance toward the current one.
                let from = previous.positions.point(0)
                let to = frame.positions.point(0)
                var remaining = hypot(to.x - from.x, to.y - from.y)
                for ms in [33, 17] {
                    let blend = Playback.blend(
                        at: deadline - .milliseconds(ms), until: session.trafficDeadline)
                    let pose = VehiclePose(
                        positions: frame.positions, motion: frame.motion, at: 0, blend: blend)
                    let distance = hypot(to.x - pose.point.x, to.y - pose.point.y)
                    precondition(distance > 0 && distance < remaining)
                    remaining = distance
                }
                // The scene becoming inactive stops play and queues a final save.
                session.playing = false
                precondition(session.trafficDeadline == nil)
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
        precondition(session.trafficDeadline == nil)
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

    private static func checkMotion() {
        let end = ContinuousClock.now
        precondition(Playback.blend(at: end - .milliseconds(80), until: end) == 0)
        precondition(Playback.blend(at: end - .milliseconds(25), until: end) == 0.5)
        precondition(Playback.blend(at: end + .seconds(1), until: end) == 1)
        precondition(Playback.blend(at: end - .milliseconds(25), until: nil) == 1)

        // The second row turns through the seam at ±π. Include acceleration on both axes.
        let positions: [Float] = [1, 2, 0, 0, 0, 14, 8, -3, 1, 3]
        let motion: [Float] = [1, 2, 0, 0, 0, 10, 4, 3, 2, -1]
        func pose(_ t: CGFloat) -> VehiclePose {
            VehiclePose(positions: positions, motion: motion, at: VehiclePose.stride, blend: t)
        }
        precondition(pose(0).point == CGPoint(x: 10, y: 4))
        precondition(pose(0.5).point == CGPoint(x: 12.5, y: 5.75))
        precondition(abs(pose(0.5).heading - .pi) < 0.00001 && pose(0.5).isBus)
        precondition(pose(1).point == CGPoint(x: 14, y: 8))
        let stopped = VehiclePose(positions: positions, motion: motion, at: 0, blend: 0.5)
        precondition(stopped.point == CGPoint(x: 1, y: 2) && !stopped.isBus)
    }
}
