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
    func showMarks(_ marks: [MapMark]) {
        let shown = accessibilityElements as? [UIAccessibilityElement] ?? []
        guard !marks.isEmpty || !shown.isEmpty else { return }
        let same = shown.map(\.accessibilityLabel) == marks.map(\.label)
        let elements = same ? shown : marks.map { mark in
            let element = UIAccessibilityElement(accessibilityContainer: self)
            element.accessibilityLabel = mark.label
            element.accessibilityTraits = .image
            return element
        }
        for (element, mark) in zip(elements, marks) {
            element.accessibilityFrameInContainerSpace = CGRect(x: mark.at.x - 22, y: mark.at.y - 22, width: 44, height: 44)
        }
        if !same { accessibilityElements = elements }
    }
}
#endif
