// swift-tools-version:5.9
// Not the app: compiles and tests what needs no iPhone, on Linux too, in seconds instead of a Mac's minutes.
import PackageDescription

let package = Package(
    name: "Radiolet",
    platforms: [.iOS(.v16), .macOS(.v13)],
    targets: [
        .target(
            name: "Radiolet", path: "Radiolet", exclude: ["Assets.xcassets", "en.lproj", "tr.lproj"],
            sources: [
                "Basics.swift", "Explore.swift", "History.swift", "IcyText.swift", "Net.swift", "Settings.swift",
                "Share.swift", "Songs.swift", "Stations.swift", "Suggest.swift", "Taste.swift",
            ]
        ),
        .testTarget(name: "RadioletTests", dependencies: ["Radiolet"], path: "RadioletTests"),
    ]
)
