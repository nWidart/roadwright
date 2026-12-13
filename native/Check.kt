import uniffi.roadwright_native.Game
import uniffi.roadwright_native.restore

fun main() {
    val game = Game(37u)
    val status = game.advance(100u)
    val copy = checkNotNull(restore(game.save()))
    check(copy.advance(1u).tick == status.tick + 1u)
    game.advance(1u)
    check(copy.save().contentEquals(game.save()))
}
