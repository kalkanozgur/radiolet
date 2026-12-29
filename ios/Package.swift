// swift-tools-version:5.9
// Not the app: compiles and tests what needs no iPhone, on Linux too, in seconds instead of a Mac's minutes.
import PackageDescription

let package = Package(
    name: "Radiolet",
    platforms: [.iOS(.v16), .macOS(.v13)],
    targets: [
        .target(
            name: "Radiolet", path: "Radiolet",
            exclude: [
                "Assets.xcassets", "en.lproj", "tr.lproj", "ContentView.swift", "HistoryView.swift", "IcyReader.swift",
                "Library.swift", "Pictures.swift", "Player.swift", "RadioletApp.swift", "SearchView.swift", "SettingsView.swift",
            ]
        ),
        .testTarget(name: "RadioletTests", dependencies: ["Radiolet"], path: "RadioletTests"),
    ]
)
