import CoreGraphics

// Which labels on new roads show. The newest is the last and comes first.
enum NotePlaces {
    // Centred over its road, clear of the tail.
    static func box(at point: CGPoint, size: CGSize) -> CGRect {
        CGRect(x: point.x - size.width / 2, y: point.y - 9 - size.height, width: size.width, height: size.height)
    }

    // `most` is only there far out. Then a label must also be whole.
    static func shown(_ boxes: [CGRect], room: CGRect, taken: [CGRect], most: Int?, covers: (CGRect) -> Bool) -> [Bool] {
        var taken = taken, left = most ?? .max
        var result = Array(repeating: false, count: boxes.count)
        for i in boxes.indices.reversed() where left > 0 {
            let box = boxes[i]
            guard most == nil ? room.intersects(box) : room.contains(box), box.minY >= room.minY, box.maxY <= room.maxY,
                  !taken.contains(where: box.intersects), !covers(box) else { continue }
            taken.append(box)
            left -= 1
            result[i] = true
        }
        return result
    }
}
