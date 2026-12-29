import SwiftUI

@main
struct RadioletApp: App {
    @StateObject private var player = Player()
    @StateObject private var library = Library.shared

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(player)
                .environmentObject(library)
                .onOpenURL { url in
                    guard let item = Share.parse(url) else { return library.notice = t("bad_link") }
                    // While the question of an earlier link is on its way out, a new one would not show.
                    library.received = nil
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { library.received = item }
                }
        }
    }
}
