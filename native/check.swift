import Foundation

@main
struct Check {
    static func main() {
        let game = Game(seed: 37)
        let status = game.advance(steps: 100)
        // Rust sends the float arrays of a Status as little-endian bytes.
        var bytes = (data: Data([0, 0, 0, 8, 0, 0, 0x80, 0x3f, 0, 0, 0x20, 0xc0]), offset: 0)
        precondition(try! FfiConverterTypePackedFloats.read(from: &bytes) == [1, -2.5])
        let copy = restore(bytes: game.save())!
        precondition(copy.advance(steps: 1).tick == status.tick + 1)
        _ = game.advance(steps: 1)
        precondition(copy.save() == game.save())
    }
}
