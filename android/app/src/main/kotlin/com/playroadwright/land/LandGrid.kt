package com.playroadwright.land

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.asComposePath
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.playroadwright.game.MapPaths
import com.playroadwright.game.land.LandTile
import com.playroadwright.game.land.tileRadius
import com.playroadwright.game.land.tileTokens
import com.playroadwright.ink
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.paint
import com.playroadwright.map.path
import com.playroadwright.paper
import com.playroadwright.progression.ProgressGlyphs
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.sun
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

// The land around the town, tile by tile, over its terrain and roads.
// The picture uses the world coordinates of the main map. A tile next to
// the town shows a plus when a token can buy it. Each button is a full
// tile wide, even when its plus is small. Ported from the iOS LandGrid.
// With `scouting`, every tile next to the town can be chosen, also without
// a token, and the tiles have the names that Rust writes in the card. A
// tile in `swaps` can go back for the chosen one.
@Composable
internal fun LandGrid(
    map: MapPaths, selection: LandTile?, enabled: Boolean, choose: (LandTile?) -> Unit, modifier: Modifier,
    scouting: Boolean = false, swaps: Set<LandTile> = emptySet(),
) {
    val radius = map.tileRadius
    val owned = remember(map) { LandTile.tiles(map.snapshot.unlocked) }
    val neighbours = remember(map) { LandTile.tiles(map.snapshot.unlockable) }
    val shape = RoundedCornerShape(16.dp)
    Box(
        modifier.aspectRatio(1f).clip(shape).background(GRASS)
            .border(1.dp, ink.copy(alpha = 0.35f), shape),
    ) {
        Terrain(map, Modifier.matchParentSize())
        Column(Modifier.fillMaxSize()) {
            for (y in -radius..radius) {
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    for (x in -radius..radius) {
                        val tile = LandTile(x, y)
                        val adjacent = tile in neighbours
                        val available = adjacent && (scouting || map.tileTokens > 0)
                        val selected = available && selection == tile
                        Box(
                            Modifier.weight(1f).fillMaxSize()
                                .background(ink.copy(alpha = if (tile in owned) 0f else if (adjacent) 0.12f else 0.52f))
                                .border(1.dp, Color.White.copy(alpha = 0.55f))
                                .then(if (selected) Modifier.border(4.dp, sun) else Modifier)
                                .selectable(selected, enabled && available, Role.Button) {
                                    choose(if (selected) null else tile)
                                }
                                .semantics {
                                    contentDescription = "Tile ${if (scouting) tile.coordinates else tile.name(radius)}"
                                    stateDescription = when {
                                        tile in swaps -> "Owned, can be exchanged"
                                        tile in owned -> "Owned"
                                        available -> "Available"
                                        else -> "Locked"
                                    }
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            if (available) {
                                Box(
                                    Modifier.size(30.dp).background(if (selected) sun else paper, CircleShape),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    GlyphImage(if (selected) Glyph.CHECK else ProgressGlyphs.PLUS, size = 16.dp)
                                }
                            } else if (adjacent) {
                                GlyphImage(ProgressGlyphs.LOCK, Modifier.alpha(0.65f), size = 13.dp)
                            }
                            if (scouting && (adjacent || tile in owned)) TileName(tile, tile in swaps)
                        }
                    }
                }
            }
        }
    }
}

// Water, rock, fertile soil and roads, scaled so the grid fits the box.
// The map view keeps its own shapes inside the view, so these are built
// here, off the main thread, and the last ones show until the new are made.
@Composable
private fun Terrain(map: MapPaths, modifier: Modifier) {
    var shapes by remember { mutableStateOf<LandShapes?>(null) }
    LaunchedEffect(map) { shapes = withContext(Dispatchers.Default) { LandShapes(map) } }
    val current = shapes ?: return
    Spacer(
        modifier.drawWithCache {
            val info = current.map.snapshot.tiles
            val scale = size.width / (info[3] * (2 * info[4] + 1))
            // Strokes change only with the size of the box.
            val terrain = current.terrain.map { (piece, path) ->
                val style = if (piece.kind == 2) Stroke(maxOf(piece.width, 2 / scale), join = StrokeJoin.Round) else Fill
                Triple(path, TERRAIN[piece.kind] ?: WATER, style)
            }
            val roads = current.roads.map { (road, path) ->
                path to Stroke(maxOf(road.width, 1.5f / scale), cap = StrokeCap.Round, join = StrokeJoin.Round)
            }
            onDrawBehind {
                translate(size.width / 2 - info[1] * scale, size.height / 2 - info[2] * scale) {
                    scale(scale, scale, Offset.Zero) {
                        for ((path, color, style) in terrain) drawPath(path, color, style = style)
                        for ((path, style) in roads) drawPath(path, ink, style = style)
                    }
                }
            }
        },
    )
}

// The paths of one map, ready to draw.
private class LandShapes(val map: MapPaths) {
    val terrain = map.terrain.map { it to it.line.path().asComposePath() }
    val roads = map.roads.map { it to it.line.path().asComposePath() }
}

private val GRASS = Color(MapArtwork.GRASS)

private val WATER = Color(paint(0x74c7ec))

// Rock and fertile soil. Any other kind is water.
private val TERRAIN = mapOf(1 to Color(0xFF8E8E93), 3 to Color(0xFF34C759))
