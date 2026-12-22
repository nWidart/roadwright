import CoreGraphics
#if canImport(UIKit)
import UIKit
#endif

// A mark on the map that VoiceOver can find. The map itself is a picture.
struct MapMark: Equatable {
    let label: String
    let at: CGPoint
}

#if canImport(UIKit)
extension UIView {
    // Keep the elements while only the camera moves, or VoiceOver loses its place.
    // This runs at every traffic frame in 3D, so it makes no lists.
    func showMarks(_ marks: [MapMark], project: (CGPoint) -> CGPoint) {
        let shown = accessibilityElements as? [UIAccessibilityElement] ?? []
        guard !marks.isEmpty || !shown.isEmpty else { return }
        let same = shown.count == marks.count
            && zip(shown, marks).allSatisfy { $0.accessibilityLabel == $1.label }
        let elements = same ? shown : marks.map { mark in
            let element = UIAccessibilityElement(accessibilityContainer: self)
            element.accessibilityLabel = mark.label
            element.accessibilityTraits = .image
            return element
        }
        for (element, mark) in zip(elements, marks) {
            let at = project(mark.at)
            element.accessibilityFrameInContainerSpace = CGRect(x: at.x - 22, y: at.y - 22, width: 44, height: 44)
        }
        if !same { accessibilityElements = elements }
    }
}
#endif
