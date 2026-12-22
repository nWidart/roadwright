import SwiftUI

// The reference of the web, written for touch. The words come from Rust.
struct HelpSheet: View {
    // Nothing here follows the clock, so a step does not ask for the words again.
    let session: Session
    @State private var numbered = false
    @State private var search = ""
    @AppStorage("showLevelHints") private var showHints = true
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        // This build always has the 3D map.
        let topics = helpTopics(numbered: numbered, tilted: true, search: search)
        NavigationStack {
            List {
                if search.isEmpty {
                    Section {
                        Button {
                            showHints = true
                            session.foldGuide(false)
                            dismiss()
                            if session.bar == .menu { session.toggleMenu() }
                        } label: {
                            Label("Show hints again", systemImage: "lightbulb.fill").frame(minHeight: 32)
                        }
                    }
                }
                ForEach(topics, id: \.title) { topic in
                    Section(topic.title) {
                        ForEach(topic.entries, id: \.name) { entry in
                            VStack(alignment: .leading, spacing: 4) {
                                Text(entry.name).font(.headline)
                                Text(entry.detail).font(.subheadline)
                            }
                            .accessibilityElement(children: .combine)
                        }
                    }
                }
                if topics.isEmpty { Text("No results") }
            }
            .searchable(text: $search, placement: .navigationBarDrawer(displayMode: .always), prompt: "Search help")
            .autocorrectionDisabled()
            .scrollContentBackground(.hidden).background(paper)
            .navigationTitle("Help").navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } }
            }
        }
        .foregroundStyle(ink).tint(ink)
        .preferredColorScheme(.light)
        .presentationBackground(paper).presentationDragIndicator(.visible)
        .task { numbered = await session.numberedTown() }
    }
}
