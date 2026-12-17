import Foundation
import QuartzCore

enum TrafficRefresh {
    static func range(maximum: Int, lowPower: Bool, thermal: ProcessInfo.ThermalState) -> CAFrameRateRange {
        let limited = lowPower || thermal == .serious || thermal == .critical
        let peak = Float(min(maximum > 0 ? maximum : 60, limited ? 60 : 120))
        return CAFrameRateRange(minimum: min(30, peak), maximum: peak, preferred: peak)
    }
}

#if canImport(UIKit)
import UIKit

// Only traffic and signal lamps change between edits. Keep the much larger
// terrain and street drawing in the map underneath this transparent view.
final class TrafficView: UIView {
    var render: ((CGContext) -> Void)?
    private var link: CADisplayLink?
    private var animating = false

    func update(playing: Bool, moving: Bool) {
        isHidden = !playing
        animating = playing && moving
        updateLink()
        // The link already draws the latest status. With no cars, still
        // clear the last vehicle and update the lamps when the town changes.
        if playing && link == nil { setNeedsDisplay() }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        link?.invalidate()
        link = nil
        updateLink()
    }

    private func updateLink() {
        guard animating, let scene = window?.windowScene else {
            link?.invalidate()
            link = nil
            return
        }
        let process = ProcessInfo.processInfo
        let range = TrafficRefresh.range(maximum: scene.screen.maximumFramesPerSecond,
            lowPower: process.isLowPowerModeEnabled, thermal: process.thermalState)
        guard let display = link ?? makeLink(for: scene) else { return }
        if display.preferredFrameRateRange != range { display.preferredFrameRateRange = range }
        if link == nil {
            display.add(to: .main, forMode: .common)
            link = display
        }
    }

    private func makeLink(for scene: UIWindowScene) -> CADisplayLink? {
        #if compiler(>=6.4)
        if #available(iOS 27, *) {
            return scene.displayLink(target: self, selector: #selector(refresh))
        }
        #endif
        return scene.screen.displayLink(withTarget: self, selector: #selector(refresh))
    }

    @objc private func refresh() { setNeedsDisplay() }

    override func draw(_ rect: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext() else { return }
        #if ZOOM_BENCHMARK
        let start = CACurrentMediaTime()
        let cpu = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
        ZoomBenchmark.frame.trafficDraws += 1
        defer {
            ZoomBenchmark.frame.trafficCpuMs += Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - cpu) / 1e6
            ZoomBenchmark.frame.trafficMs += (CACurrentMediaTime() - start) * 1000
        }
        #endif
        render?(ctx)
    }
}
#endif
