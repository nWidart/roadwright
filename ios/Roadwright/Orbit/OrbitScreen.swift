#if canImport(UIKit)
import SwiftUI

// The same Metal view stays mounted when the player switches tools.
struct OrbitScreen: View {
    @ObservedObject var session: Session
    @ObservedObject var cloud: CloudSaves

    var body: some View {
        OrbitMapScreen(session: session, owner: cloud.user?.id)
            .id(cloud.user?.id)
    }
}

@MainActor
final class OrbitControls: ObservableObject {
    weak var view: OrbitView?
    weak var overhead: MapView?
    @Published var failed = false
    @Published var choice: OrbitChoice
    private let owner: UUID?

    init(owner: UUID?) {
        self.owner = owner
        choice = OrbitChoice.load(owner: owner)
    }

    func remember(_ newChoice: OrbitChoice) {
        guard choice != newChoice else { return }
        choice = newChoice
        choice.save(owner: owner)
    }
}

// The card under a held finger may need the place of these buttons.
private struct GivesWayToReading: ViewModifier {
    @ObservedObject var study: MapStudy

    func body(content: Content) -> some View {
        content.opacity(study.reading == nil ? 1 : 0)
    }
}

private struct OrbitMapScreen: View {
    @ObservedObject var session: Session
    @StateObject private var controls: OrbitControls
    @State private var panel = false
    @Environment(\.verticalSizeClass) private var height
    @Environment(\.scenePhase) private var phase

    init(session: Session, owner: UUID?) {
        self.session = session
        _controls = StateObject(wrappedValue: OrbitControls(owner: owner))
    }

    private var available: Bool {
        !controls.failed && !session.loading && session.map?.snapshot.orbit != nil
    }

    var body: some View {
        ZStack(alignment: .topTrailing) {
            if available && controls.choice.enabled {
                OrbitSurface(session: session, controls: controls).ignoresSafeArea()
            } else {
                TownSurface(session: session, connect: { controls.overhead = $0 }).ignoresSafeArea()
            }
            if available && !session.planningAreas && session.bar != .menu {
                let besideHeights = session.showsRoadHeights && height == .compact
                let compact = height == .compact && session.overlay != nil
                let layout = compact ? AnyLayout(HStackLayout(spacing: 4)) : AnyLayout(VStackLayout(spacing: 4))
                layout {
                    Button(controls.choice.enabled ? "2D" : "3D") {
                        if controls.choice.enabled {
                            controls.view?.finishNavigation(keepFit: false)
                        } else {
                            controls.overhead?.keepCamera()
                        }
                        var choice = controls.choice
                        choice.enabled.toggle()
                        controls.remember(choice)
                    }
                    .accessibilityLabel(controls.choice.enabled ? "Switch to 2D" : "Switch to 3D")
                    if controls.choice.enabled {
                        Button {
                            controls.view?.finishNavigation()
                            panel = true
                        } label: {
                            Image(systemName: "location.north.fill")
                                .rotationEffect(.radians(controls.choice.angle))
                        }
                        .accessibilityLabel("Camera")
                        .accessibilityAction(named: "Pan left") { controls.view?.adjust(pan: CGPoint(x: 96, y: 0)) }
                        .accessibilityAction(named: "Pan right") { controls.view?.adjust(pan: CGPoint(x: -96, y: 0)) }
                        .accessibilityAction(named: "Pan up") { controls.view?.adjust(pan: CGPoint(x: 0, y: 96)) }
                        .accessibilityAction(named: "Pan down") { controls.view?.adjust(pan: CGPoint(x: 0, y: -96)) }
                        .popover(isPresented: $panel) {
                            cameraPanel.presentationCompactAdaptation(.popover)
                        }
                    }
                }
                .buttonStyle(OrbitButton())
                .modifier(GivesWayToReading(study: session.mapStudy))
                .padding(.horizontal, 10).padding(.top, session.barHeight + 12 + (compact || !session.showsLayerKey ? 0 : session.legendHeight))
                .frame(maxWidth: .infinity, alignment: besideHeights ? .leading : .trailing)
            }
        }
        .onChange(of: phase) { _, next in
            if next != .active { controls.view?.finishNavigation() }
        }
    }

    private var cameraPanel: some View {
        VStack(spacing: 6) {
            Text("Camera").font(.headline)
            HStack {
                Button("−45°") { controls.view?.adjust(rotation: -.pi / 4) }
                Button("North") { controls.view?.adjust(rotation: -controls.choice.angle) }
                Button("+45°") { controls.view?.adjust(rotation: .pi / 4) }
            }
            HStack {
                Text("Tilt")
                Slider(value: Binding(get: { controls.choice.elevation }, set: {
                    controls.view?.adjust(tilt: $0 - controls.choice.elevation)
                }), in: 0.44...1.25)
                .accessibilityLabel("Camera elevation")
                .accessibilityValue("\(Int((controls.choice.elevation * 180 / .pi).rounded())) degrees")
                Text("\(Int((controls.choice.elevation * 180 / .pi).rounded()))°")
            }
            HStack {
                Button("−") { controls.view?.adjust(scale: 0.7) }.accessibilityLabel("Zoom out")
                Button("Isometric") {
                    let reset = OrbitChoice()
                    controls.view?.adjust(rotation: reset.angle - controls.choice.angle,
                                          tilt: reset.elevation - controls.choice.elevation)
                }
                Button("+") { controls.view?.adjust(scale: 1 / 0.7) }.accessibilityLabel("Zoom in")
            }
            Button("Fit town") {
                controls.view?.fit()
                panel = false
            }
            Text(session.drawing
                 ? "Edit with one finger. Pan, pinch or twist with two. Use the slider to tilt."
                 : "Pinch to zoom. Twist to turn. Slide two fingers vertically to tilt. Tap to inspect.")
                .font(.caption).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
        }
        .buttonStyle(OrbitButton()).padding(12).frame(width: 272)
        .foregroundStyle(ink).tint(ink).background(paper)
    }
}

private struct OrbitButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(.subheadline.bold()).foregroundStyle(ink)
            .padding(.horizontal, 8).frame(minWidth: 44, minHeight: 44)
            .background(configuration.isPressed ? sun : paper, in: Capsule())
            .overlay(Capsule().stroke(ink.opacity(0.25)))
            .shadow(color: ink.opacity(0.12), radius: 2, y: 1)
            .contentShape(Rectangle())
    }
}

struct OrbitSurface: UIViewRepresentable {
    @ObservedObject var session: Session
    let controls: OrbitControls

    var planner: AreaPlanner? = nil

    func makeUIView(context: Context) -> OrbitView {
        OrbitView(session: session, controls: controls, planner: planner)
    }

    func updateUIView(_ view: OrbitView, context: Context) {
        view.refresh()
    }

    static func dismantleUIView(_ view: OrbitView, coordinator: ()) {
        view.stop()
    }
}
#endif
