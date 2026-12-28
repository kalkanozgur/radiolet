import Foundation

/// A text of Localizable.strings; `value` fills its blank.
func t(_ key: String, _ value: Any? = nil) -> String {
    let text = NSLocalizedString(key, comment: "")
    return value.map { text.replacingOccurrences(of: "%@", with: "\($0)") } ?? text
}

extension Sequence {
    /// The first element of each key, in order.
    func unique<Key: Hashable>(by key: (Element) -> Key) -> [Element] {
        var seen = Set<Key>()
        return filter { seen.insert(key($0)).inserted }
    }
}

extension String {
    /// Names come from the network and must not break a line.
    var withoutControls: String {
        String(String.UnicodeScalarView(unicodeScalars.map { $0.properties.generalCategory == .control ? " " : $0 }))
    }

    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }

    /// The parts around the first `mark`; nil when it is not there.
    func halves(at mark: String) -> (String, String)? {
        range(of: mark).map { (String(self[..<$0.lowerBound]), String(self[$0.upperBound...])) }
    }

    /// For the value of a question in an address.
    var escaped: String {
        let plain = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._")
        return addingPercentEncoding(withAllowedCharacters: plain) ?? ""
    }
}

/// All answers, asked for at once and in the order of the questions; after `most` seconds the rest count as failed.
func together<T>(_ questions: [() async throws -> T], most: Double? = nil) async -> [Result<T, Error>] {
    await withTaskGroup(of: (Int, Result<T, Error>)?.self) { group in
        for (i, ask) in questions.enumerated() {
            group.addTask {
                do { return (i, .success(try await ask())) } catch { return (i, .failure(error)) }
            }
        }
        if let most {
            group.addTask {
                try? await Task.sleep(nanoseconds: UInt64(most * 1_000_000_000))
                return nil
            }
        }
        var answers = [Result<T, Error>](repeating: .failure(URLError(.timedOut)), count: questions.count)
        var left = questions.count
        while left > 0, let next = await group.next() {
            guard let (i, answer) = next else { break }
            answers[i] = answer
            left -= 1
        }
        group.cancelAll()
        return answers
    }
}
