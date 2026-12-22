import CoreGraphics

// Where a reading goes, so that neither the finger nor the hand covers it.
enum ReadingPlace {
    // Clear of the bars and of the finger. On a phone on its side the bars can
    // leave too little, and then the card may cover a bar.
    static func frame(_ size: CGSize, finger: CGPoint, target: CGRect?, in clear: CGRect, else whole: CGRect) -> CGRect {
        let most = max(finger.y - 44 - clear.minY, clear.maxY - finger.y - 44)
        return frame(size, finger: finger, target: target, in: size.height <= most ? clear : whole)
    }

    static func frame(_ size: CGSize, finger: CGPoint, target: CGRect?, in room: CGRect) -> CGRect {
        // Point towards the middle, away from the edge.
        let left = finger.x < room.midX ? finger.x + 20 : finger.x - size.width - 20
        let above = min(finger.y - 44, (target?.minY ?? finger.y) - 10) - size.height
        let below = max(finger.y + 44, (target?.maxY ?? finger.y) + 10)
        // What the finger reads can be longer than the screen. Then the card
        // stays by the finger.
        let near = finger.y - 44 - size.height
        let top = above >= room.minY ? above : near >= room.minY ? near : below
        return CGRect(x: max(room.minX, min(left, room.maxX - size.width)),
                      y: max(room.minY, min(top, room.maxY - size.height)), width: size.width, height: size.height)
    }
}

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
