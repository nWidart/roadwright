import SwiftUI

struct NewGame: View {
    let slots: [Slot]
    let start: (Source) -> Void
    @State private var name = ""
    @State private var classic: ClassicMap?
    @State private var randomSeed = UInt32.random(in: .min ... .max)
    @State private var seedText = ""
    private enum Field { case name, seed }
    @FocusState private var editing: Field?

    private var map: StartMap? {
        if let classic { return .classic(classic) }
        return seedText.isEmpty ? .seed(randomSeed) : StartMap(seedText: seedText)
    }

    private var longName: Bool {
        name.trimmingCharacters(in: .whitespacesAndNewlines).utf16.count > Town.nameLimit
    }

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    Text("Campaign").font(.title2.bold())
                    Text("Earn money and unlock tools through missions. This town autosaves separately.")
                        .font(.subheadline)
                    Text("Town name").font(.headline)
                    TextField("Town name", text: $name,
                              prompt: Text(map?.suggestedName(in: slots) ?? "Town name")
                                .foregroundStyle(ink.opacity(0.65)))
                        .accessibilityLabel("Town name")
                        .textInputAutocapitalization(.words)
                        .autocorrectionDisabled()
                        .focused($editing, equals: .name)
                        .padding(.horizontal, 14).frame(minHeight: 48)
                        .catalogueCard(false)
                    if longName {
                        Text("Use a shorter town name. Some symbols count twice towards the 48 character limit.")
                            .font(.footnote).foregroundStyle(.red)
                    }
                    Text("Map").font(.headline).padding(.top, 8)
                    generated
                    option(.hamlet, "house.and.flag.fill", "Start small on the original map.")
                    Text("Scenarios").font(.headline).padding(.top, 8)
                    option(.river, "water.waves", "Get six residents to work on the opposite bank.")
                    option(.freight, "truck.box.fill", "Deliver six farm loads to shops at least 250 m west of the farms.")
                    option(.peak, "sunrise.fill", "Get eight office workers in on time in a single day.")
                }
                .padding(18)
            }
            .scrollDismissesKeyboard(.immediately)
            if editing == nil {
                Button {
                    if let map { start(.new(map, name: name)) }
                } label: {
                    Text("Start game").capsuleAction()
                }
                .disabled(map == nil || longName)
                .opacity(map == nil || longName ? 0.45 : 1)
                .padding(.horizontal, 18).padding(.vertical, 8)
            }
        }
        .background(paper)
        .navigationTitle("New game")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if editing != nil {
                Button("Done") { editing = nil }
            }
        }
    }

    private var generated: some View {
        VStack(alignment: .leading, spacing: 4) {
            Button {
                editing = nil
                classic = nil
            } label: {
                choice(seedText.isEmpty ? "Random map" : "Seeded map", "dice.fill",
                       "Roll the dice or enter a map seed.", selected: classic == nil)
            }
            if classic == nil {
                HStack {
                    TextField("Map seed", text: $seedText,
                              prompt: Text(String(randomSeed)).foregroundStyle(ink.opacity(0.65)))
                        .accessibilityLabel("Map seed")
                        .keyboardType(.numberPad).monospacedDigit()
                        .focused($editing, equals: .seed)
                        .padding(.horizontal, 12).frame(minHeight: 44)
                        .background(.white, in: RoundedRectangle(cornerRadius: 10))
                    Button {
                        editing = nil
                        seedText = ""
                        randomSeed = .random(in: .min ... .max)
                    } label: {
                        Image(systemName: "arrow.triangle.2.circlepath").font(.headline)
                            .frame(width: 44, height: 44).background(sun, in: Circle())
                    }
                    .accessibilityLabel("Roll a random seed")
                }
                .padding(.horizontal, 12).padding(.bottom, 12)
                if map == nil {
                    Text("Enter a whole number from 0 to 4294967295.")
                        .font(.footnote).foregroundStyle(.red).padding([.horizontal, .bottom], 12)
                }
            }
        }
        .catalogueCard(classic == nil)
    }

    private func option(_ value: ClassicMap, _ icon: String, _ detail: String) -> some View {
        Button {
            editing = nil
            classic = value
        } label: {
            choice(value.title, icon, detail, selected: classic == value)
                .catalogueCard(classic == value)
        }
    }

    private func choice(_ title: String, _ icon: String, _ detail: String, selected: Bool) -> some View {
        HStack(spacing: 12) {
            Image(systemName: icon).font(.title2).frame(width: 32)
            VStack(alignment: .leading, spacing: 3) {
                Text(title).font(.headline)
                Text(detail).font(.subheadline).foregroundStyle(ink.opacity(0.78))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Image(systemName: selected ? "checkmark.circle.fill" : "circle")
                .font(.title3).opacity(selected ? 1 : 0.35)
        }
        .padding(14).contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}
