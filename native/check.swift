import Foundation

@main
struct Check {
    static func main() {
        let game = Game(seed: 37)
        let status = game.advance(steps: 100)
        let copy = restore(bytes: game.save())!
        precondition(copy.advance(steps: 1).tick == status.tick + 1)
        _ = game.advance(steps: 1)
        precondition(copy.save() == game.save())
    }
}
