import SwiftUI

struct TownSaveActions: View {
    let slot: Slot
    @ObservedObject var session: Session
    let load: (Source) -> Void
    @State private var copied: String?
    @State private var naming = false
    @State private var name = ""
    @State private var starting = false

    var body: some View {
        VStack(alignment: .leading) {
            PracticeButton(session: session, load: load) {
                Label("All-tools copy", systemImage: "hammer").capsuleAction()
            }
            Text("Practice in a separate autosave with this layout. Free roads and buses are optional. Sandbox starts fresh and saves nothing.")
                .font(.subheadline)
            ViewThatFits(in: .horizontal) {
                HStack { actions }
                VStack { actions }
            }
            if let copied {
                Text("Saved “\(copied)” below. Autosave stays here.").font(.subheadline)
            }
        }
        .onChange(of: session.slots.count) { before, after in
            // Only a named copy adds a slot while this town stays open.
            if after > before && session.slots.first?.id == slot.id {
                copied = session.slots.dropFirst().first?.title
            } else {
                copied = nil
            }
        }
        // The buttons change places when the screen turns, so they cannot
        // hold their questions.
        .alert("Save a named copy", isPresented: $naming) {
            TextField("Town name", text: $name)
            Button("Cancel", role: .cancel) {}
            let title = name.trimmingCharacters(in: .whitespacesAndNewlines)
            Button("Save copy") { session.saveCopy(title) }
                .disabled(!session.slots.accepts(title))
        } message: {
            Text("Choose a unique name up to 48 characters. Autosave will continue in “\(slot.title)”.")
        }
        .modifier(SandboxQuestion(slot: slot, exiting: false, load: load, asking: $starting))
    }

    @ViewBuilder private var actions: some View {
        Button {
            name = session.slots.suggestedName(slot.title, copy: true)
            naming = true
        } label: {
            Label("Save a copy", systemImage: "doc.on.doc").capsuleAction(primary: false)
        }
        Button { starting = true } label: {
            Label("Start sandbox", systemImage: "hammer").capsuleAction(primary: false)
        }
    }
}

struct PracticeButton<Content: View>: View {
    @ObservedObject var session: Session
    let load: (Source) -> Void
    @ViewBuilder let label: () -> Content
    @State private var showing = false
    @State private var pending: Source?

    var body: some View {
        if let original = session.slots.first, !session.sandbox {
            Button { showing = true } label: { label() }
                .sheet(isPresented: $showing, onDismiss: {
                    if let pending {
                        self.pending = nil
                        load(pending)
                    }
                }) {
                    PracticeForm(original: original.title, session: session) { pending = $0 }
                }
        }
    }
}

// It holds the name itself, so that the sheet opens with the suggested one.
private struct PracticeForm: View {
    let original: String
    @ObservedObject var session: Session
    let create: (Source) -> Void
    @State private var name: String
    @State private var freeBuild = true
    @Environment(\.dismiss) private var dismiss

    init(original: String, session: Session, create: @escaping (Source) -> Void) {
        self.original = original
        self.session = session
        self.create = create
        _name = State(initialValue: session.slots.suggestedName(original, copy: true))
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Copy name", text: $name)
                        .autocorrectionDisabled()
                } header: {
                    Text("Copy name")
                } footer: {
                    Text("Choose a unique name up to 48 characters. The copy autosaves on this device. Open “\(original)” from your saved games to return.")
                }
                Section {
                    Toggle("Free roads and buses", isOn: $freeBuild)
                } header: {
                    Text("All tools, all tiles, unlimited buildings")
                } footer: {
                    Text(freeBuild
                        ? "No missions or daily earnings. Turn off Free build in Settings to pay again."
                        : "Roads and buses cost money. You keep your budget and daily earnings. Missions are off.")
                }
                let title = name.trimmingCharacters(in: .whitespacesAndNewlines)
                let valid = session.slots.accepts(title)
                Button {
                    create(.allTools(name: title, freeBuild: freeBuild))
                    dismiss()
                } label: {
                    Text("Create and open copy").capsuleAction()
                }
                .buttonStyle(CardPress())
                .disabled(!valid || session.loading)
                .opacity(valid ? 1 : 0.45)
                .listRowBackground(Color.clear)
            }
            .scrollContentBackground(.hidden)
            .background(paper)
            .navigationTitle("All-tools copy")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel", systemImage: "xmark") { dismiss() }
                        .labelStyle(.iconOnly)
                }
            }
        }
        .tint(ink)
        .preferredColorScheme(.light)
    }
}

struct SandboxButton: View {
    let slot: Slot
    let exiting: Bool
    let load: (Source) -> Void
    @State private var confirming = false

    var body: some View {
        Button { confirming = true } label: {
            Label(exiting ? "Exit sandbox" : "Start sandbox", systemImage: exiting ? "arrow.uturn.backward" : "hammer")
                .capsuleAction(primary: exiting)
        }
        .modifier(SandboxQuestion(slot: slot, exiting: exiting, load: load, asking: $confirming))
    }
}

private struct SandboxQuestion: ViewModifier {
    let slot: Slot
    let exiting: Bool
    let load: (Source) -> Void
    @Binding var asking: Bool

    func body(content: Content) -> some View {
        content.alert(exiting ? "Leave the sandbox?" : "Start a sandbox?", isPresented: $asking) {
            if exiting {
                Button("Exit sandbox", role: .destructive) { load(.exitSandbox) }
            } else {
                Button("Start sandbox") { load(.sandbox) }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            if exiting {
                Text("Discard everything in this sandbox and return to “\(slot.title)”.")
            } else {
                Text("Save “\(slot.title)” and restart its map with all tools, unlimited buildings and free roads and buses. No missions or earnings. Choose Exit sandbox or quit the app to discard changes and return to “\(slot.title)”.")
            }
        }
    }
}
