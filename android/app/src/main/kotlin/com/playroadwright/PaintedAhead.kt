package com.playroadwright

import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArraySet
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

// Pictures that are painted once each, away from the main thread, such as a
// sheet of vehicles for each size. A frame asks for the one it needs and for
// those it may need next. All the views share them.
class PaintedAhead<K : Any, V : Any>(
    dispatcher: CoroutineDispatcher = Dispatchers.Default.limitedParallelism(1), private val paint: (K) -> V,
) {
    private val scope = CoroutineScope(SupervisorJob() + dispatcher)
    private val made = ConcurrentHashMap<K, V>()
    private val asked: MutableSet<K> = ConcurrentHashMap.newKeySet()
    private val left = AtomicInteger()

    // Runs on the painter's thread each time there is a new picture.
    val watchers = CopyOnWriteArraySet<() -> Unit>()

    // Every picture that was asked for is there.
    val idle: Boolean get() = left.get() == 0

    // Have this picture painted, if it is not there yet.
    fun ask(key: K) {
        if (!asked.add(key)) return
        left.incrementAndGet()
        scope.launch {
            try {
                made[key] = paint(key)
            } catch (_: OutOfMemoryError) {
                // Another size stands in for it. Ask again next time.
                asked -= key
            } finally {
                left.decrementAndGet()
            }
            if (made.containsKey(key)) for (watcher in watchers) watcher()
        }
    }

    // Paint this picture here and now, unless it is there.
    fun paintNow(key: K) {
        if (asked.add(key)) made[key] = paint(key)
    }

    // This picture, or null while it is being painted.
    fun get(key: K): V? = made[key].also { if (it == null) ask(key) }

    // The picture to show in place of one that is not there yet: the one
    // with the least `distance`. Null when there is none at all.
    fun nearest(distance: (K) -> Float): V? = made.entries.minByOrNull { distance(it.key) }?.value
}
