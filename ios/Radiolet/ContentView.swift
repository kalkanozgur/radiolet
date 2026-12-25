import SwiftUI

struct ContentView: View {
    @EnvironmentObject private var player: Player
    @State private var stations = Stations.load()
    @State private var adding = false

    var body: some View {
        NavigationStack {
            List {
                if let current = player.current {
                    Section {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(current.name).font(.headline)
                            Text(player.song.isEmpty ? " " : player.song)
                                .foregroundStyle(.secondary)
                        }
                        Button {
                            player.toggle()
                        } label: {
                            Label(player.playing ? "Durdur" : "Çal",
                                  systemImage: player.playing ? "pause.fill" : "play.fill")
                        }
                    }
                }
                Section {
                    ForEach(stations) { station in
                        Button(station.name) { player.play(station) }
                    }
                    .onDelete { offsets in
                        stations.remove(atOffsets: offsets)
                        Stations.save(stations)
                    }
                }
            }
            .navigationTitle("Radiolet")
            .toolbar {
                Button { adding = true } label: { Image(systemName: "plus") }
            }
            .sheet(isPresented: $adding) {
                AddStation { station in
                    // The address identifies a row: the same one again replaces the old entry.
                    stations.removeAll { $0.url == station.url }
                    stations.append(station)
                    Stations.save(stations)
                }
            }
        }
    }
}

struct AddStation: View {
    let onAdd: (Station) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var url = ""

    var body: some View {
        NavigationStack {
            Form {
                TextField("Ad", text: $name)
                TextField("Adres (http:// veya https://)", text: $url)
                    .keyboardType(.URL)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
            }
            .navigationTitle("Yeni istasyon")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("İptal") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Ekle") {
                        if let station = Stations.make(name: name, url: url) {
                            onAdd(station)
                            dismiss()
                        }
                    }
                    .disabled(Stations.make(name: name, url: url) == nil)
                }
            }
        }
    }
}
