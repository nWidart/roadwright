package com.playroadwright.game.scenery

import java.util.concurrent.ConcurrentHashMap
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient
import kotlinx.serialization.json.Json
import uniffi.roadwright_native.roadColour

// The flat map's colours, textures and shapes that are the same for every
// town, as ios/map-art.mjs writes them from the web's own drawing code.
// docs/native-handoff.md says how to paint them. All lengths are metres on
// the map, colours are 0xRRGGBB, and a zoom counts points for each metre.
@Serializable
class MapArt(
    val colours: MapColours,
    val ground: MapGrounds,
    val roads: RoadArt,
    val trees: List<TreeArt>,
    val vehicles: VehicleArt,
    val shelters: ShelterArt,
    val signs: SignArt,
)

@Serializable
class MapColours(
    @SerialName("INK") val ink: Int,
    @SerialName("PAPER") val paper: Int,
    @SerialName("CLOSED") val closed: Int,
    @SerialName("BRIDGE") val bridge: Int,
    @SerialName("PILLAR") val pillar: Int,
    @SerialName("REFUSED") val refused: Int,
    @SerialName("MEETS") val meets: Int,
)

@Serializable
class MapGrounds(val grass: GroundArt, val field: GroundArt, val water: GroundArt, val asphalt: GroundArt)

@Serializable
class GroundArt(val colour: Int? = null, val layers: List<GroundLayer>)

// A square picture that repeats, `metres` on a side, with a corner on the
// middle of the map. Use `far` once a pixel covers a metre or more.
@Serializable
class GroundLayer(val file: String, val far: String? = null, val metres: Float, val low: Float, val fade: List<Float>) {
    // How much of the picture shows at this zoom.
    fun alpha(zoom: Float): Float {
        val t = ((zoom - fade[0]) / (fade[1] - fade[0])).coerceIn(0f, 1f)
        return low + (1 - low) * t * t * (3 - 2 * t)
    }
}

@Serializable
class RoadArt(val kerb: Float, val farKerb: FarKerb, val surfaces: List<SurfaceArt>, val markings: List<LineArt>) {
    @Transient
    private val bySpeed = ConcurrentHashMap<Float, SurfaceArt>()

    // The surface of a road by its speed limit in metres a second. Rust
    // says which, also for a speed that no road is sold with any more.
    fun surface(speed: Float): SurfaceArt = bySpeed.getOrPut(speed) {
        val colour = roadColour(speed).toInt()
        surfaces.first { it.colour == colour }
    }
}

// The wider outline that takes over from the kerb when that gets too thin
// to see.
@Serializable
class FarKerb(val width: Float, val none: Float, val full: Float) {
    fun alpha(zoom: Float) = ((none - zoom) / (none - full)).coerceIn(0f, 1f)
}

// `raised` is the colour one level up, then two.
@Serializable
class SurfaceArt(val kmh: Int, val colour: Int, val ink: Int, val raised: List<Int>) {
    fun at(level: Int) = if (level == 0) colour else raised[minOf(level, raised.size) - 1]
}

// How to paint the lines of one kind, on a dark road when `light`. A dash
// is the length drawn and the length left out.
@Serializable
class LineArt(
    val kind: Int, val light: Boolean, val colour: Int, val alpha: Float, val width: Float,
    val cap: String, val join: String, val dash: List<Float>? = null, val start: Float = 0f,
)

@Serializable
class TreeArt(val coats: List<ShapeCoat>)

@Serializable
class VehicleArt(val detailFrom: Float, val kinds: List<VehicleKind>)

// The front bumper of a vehicle is at 0, 0, and it drives along x.
@Serializable
class VehicleKind(val length: Float, val width: Float, val looks: List<VehicleLook>)

@Serializable
class VehicleLook(val far: Int, val coats: List<ShapeCoat>)

// `people[i]` is the one who waits after i others.
@Serializable
class ShelterArt(
    val shownFrom: Float, val leastWidth: Float, val coats: List<ShapeCoat>, val people: List<List<ShapeCoat>>,
)

// The give-way sign for traffic that goes along x, with its middle at 0, 0
// and of size 1.
@Serializable
class SignArt(val giveWay: List<ShapeCoat>)

// Shapes painted as one, filled or with a line round them. `x` and `y`
// move the coat of a tree, in radii of its crown.
@Serializable
class ShapeCoat(
    val fill: Int? = null, val stroke: Int? = null, val width: Float = 0f, val alpha: Float = 1f,
    val cap: String = "butt", val join: String = "miter", val x: Float = 0f, val y: Float = 0f,
    val shapes: List<ArtShape>,
)

// One of a `box` of x, y, width and height with round corners, an `oval`
// of x, y and two radii, or a `poly` of x and y pairs.
@Serializable
class ArtShape(
    val box: FloatArray? = null, val round: Float = 0f, val oval: FloatArray? = null, val poly: FloatArray? = null,
)

// The file has more colours than a phone reads.
private val reader = Json { ignoreUnknownKeys = true }

fun readMapArt(json: String): MapArt = reader.decodeFromString(json)

fun readPlotArt(json: String): List<PlotModel> = reader.decodeFromString(json)
