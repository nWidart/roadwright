package com.playroadwright

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.playroadwright.game.LandTile
import com.playroadwright.game.MapPaths
import com.playroadwright.game.tileTokens

// The land around the town, tile by tile, over its terrain and roads.
// The picture uses the world coordinates of the main map. A tile next to
// the town shows a plus when a token can buy it. Each button is a full
// tile wide, even when its plus is small. Ported from the iOS LandGrid.
@Composable
internal fun LandGrid(map: MapPaths, selection: LandTile?, enabled: Boolean, choose: (LandTile?) -> Unit, modifier: Modifier) {
    val radius = map.snapshot.tiles[4].toInt()
    val owned = remember(map) { LandTile.tiles(map.snapshot.unlocked) }
    val neighbours = remember(map) { LandTile.tiles(map.snapshot.unlockable) }
    val shape = RoundedCornerShape(16.dp)
    Box(
        modifier.aspectRatio(1f).clip(shape).background(Color(paint(0xa8d672)))
            .border(1.dp, ink.copy(alpha = 0.35f), shape),
    ) {
        Terrain(map, Modifier.matchParentSize())
        Column(Modifier.fillMaxSize()) {
            for (y in -radius..radius) {
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    for (x in -radius..radius) {
                        val tile = LandTile(x, y)
                        val adjacent = tile in neighbours
                        val available = adjacent && map.tileTokens > 0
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
                                    contentDescription = "Tile ${tile.name(radius)}"
                                    stateDescription = when {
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
                        }
                    }
                }
            }
        }
    }
}

// Water, rock, fertile soil and roads, scaled so the grid fits the box.
@Composable
private fun Terrain(map: MapPaths, modifier: Modifier) {
    val shapes = remember(map) {
        map.terrain.map { it.kind to path(it.line, closed = it.kind != 2) } to map.roads.map { path(it.line, false) }
    }
    Canvas(modifier) {
        val info = map.snapshot.tiles
        val scale = size.width / (info[3] * (2 * info[4] + 1))
        val water = Color(paint(0x74c7ec))
        translate(size.width / 2 - info[1] * scale, size.height / 2 - info[2] * scale) {
            scale(scale, scale, Offset.Zero) {
                for ((index, piece) in shapes.first.withIndex()) {
                    val (kind, path) = piece
                    if (kind == 2) {
                        drawPath(path, water, style = Stroke(maxOf(map.terrain[index].width, 2 / scale), join = StrokeJoin.Round))
                    } else {
                        drawPath(path, if (kind == 3) Color(0xFF34C759) else if (kind == 1) Color(0xFF8E8E93) else water)
                    }
                }
                for ((index, road) in shapes.second.withIndex()) {
                    drawPath(
                        road, ink,
                        style = Stroke(maxOf(map.roads[index].width, 1.5f / scale), cap = StrokeCap.Round, join = StrokeJoin.Round))
                }
            }
        }
    }
}

private fun path(line: FloatArray, closed: Boolean): Path = Path().apply {
    if (line.size < 2) return@apply
    moveTo(line[0], line[1])
    for (k in 2 until line.size step 2) lineTo(line[k], line[k + 1])
    if (closed) close()
}
