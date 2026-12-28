import CryptoKit
import ImageIO
import UIKit

/// Drawn again no larger than needed, so only a real picture is kept; nil for anything else.
private func small(_ data: Data, side: CGFloat) -> UIImage? {
    guard let source = CGImageSourceCreateWithData(data as CFData, nil),
          let facts = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
          let width = facts[kCGImagePropertyPixelWidth] as? Int, let height = facts[kCGImagePropertyPixelHeight] as? Int,
          (1...1024).contains(width), (1...1024).contains(height), let image = UIImage(data: data) else { return nil }
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    let size = CGSize(width: side, height: side)
    return UIGraphicsImageRenderer(size: size, format: format).image { _ in image.draw(in: CGRect(origin: .zero, size: size)) }
}

/// A file name for something that comes from the network.
private func fileName(_ text: String) -> String {
    SHA256.hash(data: Data(text.utf8)).prefix(8).map { String(format: "%02x", $0) }.joined()
}

private func folder(_ place: FileManager.SearchPathDirectory, _ name: String) -> URL {
    let folder = FileManager.default.urls(for: place, in: .userDomainMask)[0].appendingPathComponent(name)
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    return folder
}

/// Covers of the songs in the history and the favorites: for their rows, and for when a song is heard again.
enum Covers {
    private static let place = folder(.applicationSupportDirectory, "covers")
    private static let ready = NSCache<NSString, UIImage>()

    static func image(_ song: String) -> UIImage? {
        if let image = ready.object(forKey: song as NSString) { return image }
        guard let image = UIImage(contentsOfFile: place.appendingPathComponent(fileName(song)).path) else { return nil }
        ready.setObject(image, forKey: song as NSString)
        return image
    }

    /// The song's cover from the network; it is kept when the song is.
    static func find(_ song: String, _ track: Track, keep: Bool) async -> UIImage? {
        guard let data = await Songs.cover(of: track), let image = small(data, side: 250) else { return nil }
        if keep {
            ready.setObject(image, forKey: song as NSString)
            try? image.jpegData(compressionQuality: 0.9)?.write(to: place.appendingPathComponent(fileName(song)))
        }
        return image
    }

    /// Removes the pictures of songs that are in neither list any more.
    static func prune(keeping songs: [Heard]) {
        let wanted = Set(songs.map { fileName($0.song) })
        for file in (try? FileManager.default.contentsOfDirectory(at: place, includingPropertiesForKeys: nil)) ?? []
            where !wanted.contains(file.lastPathComponent) {
            try? FileManager.default.removeItem(at: file)
        }
    }
}

/// The stations' logos, fetched once and kept; an empty file stands for a station that has none. When the
/// directory or the picture cannot be reached, the next start asks again.
@MainActor
enum Logos {
    private static let place = folder(.cachesDirectory, "logos")
    private static var ready = [String: UIImage?]()

    static func image(_ station: Station) async -> UIImage? {
        if let known = ready[station.url] { return known }
        let file = place.appendingPathComponent(fileName(station.url))
        if let data = try? Data(contentsOf: file) {
            ready[station.url] = .some(UIImage(data: data))
            return UIImage(data: data)
        }
        do {
            let address = try await Directory.logo(station)
            var logo: UIImage?
            if let address { logo = small(try await Net.download(address), side: 192) }
            try? (logo?.pngData() ?? Data()).write(to: file)
            ready[station.url] = .some(logo)
            return logo
        } catch {
            if !Task.isCancelled { ready[station.url] = .some(nil) }
            return nil
        }
    }
}

/// What is shared as a picture, the way a chat shows a link; the card of ShareCard.kt, card.js and card.rs.
enum ShareCard {
    private static let size = CGSize(width: 800, height: 420)

    static func draw(_ item: Share.Item, station: String, picture: UIImage?) -> UIImage {
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let accent = UIColor(red: 0x4a / 255, green: 0xde / 255, blue: 0x80 / 255, alpha: 1)
        let dim = UIColor(white: 0.7, alpha: 1)
        return UIGraphicsImageRenderer(size: size, format: format).image { context in
            UIColor(red: 0x11 / 255, green: 0x15 / 255, blue: 0x13 / 255, alpha: 1).setFill()
            context.fill(CGRect(origin: .zero, size: size))
            let side = CGRect(x: 0, y: 0, width: size.height, height: size.height)
            if let picture {
                picture.draw(in: side)
            } else {
                UIColor(red: 0x1a / 255, green: 0x20 / 255, blue: 0x1d / 255, alpha: 1).setFill()
                context.fill(side)
                let letter = NSAttributedString(
                    string: String(station.prefix(1)).uppercased(),
                    attributes: [.font: UIFont.systemFont(ofSize: 200), .foregroundColor: accent]
                )
                letter.draw(at: CGPoint(x: (side.width - letter.size().width) / 2, y: (side.height - letter.size().height) / 2))
            }
            var y: CGFloat = 36
            func write(_ text: String, _ points: CGFloat, _ color: UIColor, bold: Bool, lines: CGFloat, at top: CGFloat? = nil) {
                let font = UIFont.systemFont(ofSize: points, weight: bold ? .bold : .regular)
                let words = NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: color])
                let options: NSStringDrawingOptions = [.usesLineFragmentOrigin, .truncatesLastVisibleLine]
                let room = CGSize(width: size.width - size.height - 56, height: ceil(font.lineHeight * lines))
                let height = min(ceil(words.boundingRect(with: room, options: options, context: nil).height), room.height)
                let place = CGRect(x: size.height + 28, y: top ?? y, width: room.width, height: height)
                words.draw(with: place, options: options, context: nil)
                y = place.maxY + 10
            }
            let (artist, title) = item.isSong ? History.parts(item.text) : ("", item.text)
            write(title, 40, .white, bold: true, lines: 3)
            if !artist.isEmpty { write(artist, 32, dim, bold: false, lines: 2) }
            if item.isSong, !station.isEmpty { write(station, 28, accent, bold: true, lines: 1) }
            write("RadioLet", 24, dim, bold: false, lines: 1, at: size.height - 52)
        }
    }
}
