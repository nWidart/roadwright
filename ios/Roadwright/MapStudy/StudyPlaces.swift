import CoreGraphics

// Where a reading goes, so that neither the finger nor the hand covers it.
enum ReadingPlace {
    // The part of the map between the bars and the key of the open layer. The
    // bar at the bottom has one row on a phone on its side, and else two.
    static func room(in safe: CGRect, bar: CGFloat, key: CGFloat, onItsSide: Bool) -> CGRect {
        let top = bar + 8 + key
        return CGRect(x: safe.minX, y: safe.minY + top, width: safe.width,
                      height: max(0, safe.height - top - (onItsSide ? 68 : 116)))
    }

    // Clear of the bars and of the finger. The bars and the key lie over the
    // card, so when only the place of the key is left, the key has to go.
    static func frame(_ size: CGSize, finger: CGPoint, target: CGRect?, in safe: CGRect, bar: CGFloat, key: CGFloat,
                      onItsSide: Bool) -> (card: CGRect, overKey: Bool) {
        let clear = room(in: safe, bar: bar, key: key, onItsSide: onItsSide).insetBy(dx: 8, dy: 8)
        if let card = fit(size, finger: finger, target: target, in: clear) { return (card, false) }
        let free = room(in: safe, bar: bar, key: 0, onItsSide: onItsSide).insetBy(dx: 8, dy: 8)
        return (fit(size, finger: finger, target: target, in: free) ?? frame(size, finger: finger, target: target, in: free), key > 0)
    }

    // On a phone on its side there is often no room over or under the finger,
    // and then the card goes beside it.
    private static func fit(_ size: CGSize, finger: CGPoint, target: CGRect?, in room: CGRect) -> CGRect? {
        guard !room.isNull else { return nil }
        let most = max(finger.y - 44 - room.minY, room.maxY - finger.y - 44)
        if size.height <= most { return frame(size, finger: finger, target: target, in: room) }
        let left = finger.x < room.midX ? finger.x + 44 : finger.x - size.width - 44
        guard size.height <= room.height, left >= room.minX, left + size.width <= room.maxX else { return nil }
        return CGRect(x: left, y: max(room.minY, min(finger.y - size.height / 2, room.maxY - size.height)),
                      width: size.width, height: size.height)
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
