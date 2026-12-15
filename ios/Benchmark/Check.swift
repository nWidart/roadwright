import CoreGraphics
import Foundation

// Run before a benchmark. These checks use fixed inputs, never machine speed.
func checkMeasurements() {
    let samples = Samples(values: (1...100).reversed().map(Double.init))
    precondition(samples.percentile(50) == 50 && samples.percentile(95) == 95)
    precondition(samples.percentile(99) == 99 && samples.percentile(100) == 100)
    precondition(samples.over(50) == 50)
    precondition(Samples(values: [7]).percentile(95) == 7)

    // When drawing slips, skip the missed refreshes instead of bursting to catch up.
    let start = ContinuousClock.now
    var clock = FrameClock(start: start)
    clock.advance(at: start)
    precondition(clock.missed == 0 && clock.next > start)
    clock.advance(at: start + .milliseconds(55))
    precondition(clock.missed == 2 && clock.next > start + .milliseconds(66))
    precondition(clock.next < start + .milliseconds(67))
}

// Culling the whole city by accident would make the draw times look great.
func checkDrawing(_ context: CGContext) throws {
    let pixels = UnsafeRawBufferPointer(start: context.data, count: context.bytesPerRow * context.height)
    guard pixels.contains(where: { $0 != 0 }) else { throw BenchmarkError("Empty traffic layer") }
}
