import SwiftUI

struct LandTile: Hashable {
    let x: Int32
    let y: Int32

    func name(radius: Int32) -> String {
        let column = UnicodeScalar(65 + Int(x + radius))!
        return "\(column)\(y + radius + 1)"
    }

    static func tiles(_ coordinates: [Int32]) -> Set<Self> {
        Set(stride(from: 0, to: coordinates.count, by: 2).map {
            Self(x: coordinates[$0], y: coordinates[$0 + 1])
        })
    }
}

// The preview uses the same world coordinates as the main map. Keep each
// button a full tile wide, even when its plus sign is small.
struct LandGrid: View {
    let map: MapPaths
    @Binding var selection: LandTile?
    #if ORBIT_EXPLORATION
    let projection: OrbitAreaGrid?
    #endif

    var body: some View {
        #if ORBIT_EXPLORATION
        if let projection {
            GeometryReader { geo in
                // Project the whole grid so the terrain and button hit regions stay together.
                grid.frame(width: geo.size.width, height: geo.size.width)
                    .transformEffect(projection.transform(width: geo.size.width))
            }
            .aspectRatio(1 / projection.squash, contentMode: .fit)
        } else {
            grid
        }
        #else
        grid
        #endif
    }

    private var grid: some View {
        let info = map.snapshot.tiles
        let radius = Int32(info[4])
        let owned = LandTile.tiles(map.snapshot.unlocked)
        let neighbours = LandTile.tiles(map.snapshot.unlockable)
        return VStack(spacing: 0) {
            ForEach(-radius...radius, id: \.self) { y in
                HStack(spacing: 0) {
                    ForEach(-radius...radius, id: \.self) { x in
                        let tile = LandTile(x: x, y: y)
                        cell(tile, radius: radius, owned: owned.contains(tile), adjacent: neighbours.contains(tile))
                    }
                }
            }
        }
        .aspectRatio(1, contentMode: .fit)
        .background(terrain)
        .clipShape(RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(ink.opacity(0.35), lineWidth: 1))
    }

    private func cell(_ tile: LandTile, radius: Int32, owned: Bool, adjacent: Bool) -> some View {
        let available = adjacent && map.tileTokens > 0
        let selected = available && selection == tile
        return Button {
            selection = selected ? nil : tile
        } label: {
            ZStack {
                Rectangle().fill(ink.opacity(owned ? 0 : adjacent ? 0.12 : 0.52))
                Rectangle().strokeBorder(.white.opacity(0.55), lineWidth: 1)
                if selected {
                    Rectangle().strokeBorder(sun, lineWidth: 4)
                }
                Group {
                    if available {
                        Image(systemName: selected ? "checkmark" : "plus")
                            .font(.subheadline.bold()).frame(width: 30, height: 30)
                            .background(selected ? sun : paper, in: Circle())
                    } else if adjacent {
                        Image(systemName: "lock.fill").font(.caption).opacity(0.65)
                    }
                }
                #if ORBIT_EXPLORATION
                // Keep the glyphs upright and circular after the grid tilts.
                .scaleEffect(x: 1, y: 1 / (projection?.squash ?? 1))
                .rotationEffect(.radians(-(projection?.angle ?? 0)))
                #endif
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!available)
        .accessibilityLabel("Tile \(tile.name(radius: radius))")
        .accessibilityValue(owned ? "Owned" : available ? "Available" : "Locked")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private var terrain: some View {
        Canvas { context, size in
            let info = map.snapshot.tiles
            let scale = size.width / CGFloat(info[3] * (2 * info[4] + 1))
            context.translateBy(x: size.width / 2, y: size.height / 2)
            context.scaleBy(x: scale, y: scale)
            context.translateBy(x: -CGFloat(info[1]), y: -CGFloat(info[2]))
            let water = Color(uiColor: paint(0x74c7ec))
            for (kind, width, path) in map.terrain {
                if kind == 2 {
                    context.stroke(Path(path), with: .color(water), lineWidth: max(width, 2 / scale))
                } else {
                    let color = kind == 3 ? Color.green : kind == 1 ? Color.gray : water
                    context.fill(Path(path), with: .color(color))
                }
            }
            for road in map.roads {
                context.stroke(Path(road.path), with: .color(ink), lineWidth: max(road.width, 1.5 / scale))
            }
        }
        .background(Color(uiColor: paint(0xa8d672)))
    }
}
