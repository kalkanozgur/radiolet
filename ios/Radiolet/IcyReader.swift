import Foundation

/// Second connection that reads the ICY song title; audio bytes are thrown away.
final class IcyReader: NSObject, URLSessionDataDelegate {
    var onTitle: ((Data) -> Void)?

    private var session: URLSession?
    private var task: URLSessionDataTask?
    private var metaInt = 0        // audio bytes between two metadata blocks
    private var audioLeft = 0
    private var metaLeft = -1      // -1: next byte is the length byte
    private var block = Data()

    func start(_ url: URL) {
        stop()
        var request = URLRequest(url: url)
        request.setValue("1", forHTTPHeaderField: "Icy-MetaData")
        let session = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: .main)
        self.session = session
        task = session.dataTask(with: request)
        task?.resume()
    }

    func stop() {
        task?.cancel()
        session?.invalidateAndCancel()
        task = nil
        session = nil
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask,
                    didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        metaInt = Int((response as? HTTPURLResponse)?.value(forHTTPHeaderField: "icy-metaint") ?? "") ?? 0
        audioLeft = metaInt
        metaLeft = -1
        // No metadata: stop here, so the stream is not downloaded twice for nothing.
        completionHandler(metaInt > 0 ? .allow : .cancel)
    }

    /// The server ended it while the player may still have sound: without this no more songs would be named.
    func urlSession(_ session: URLSession, task ended: URLSessionTask, didCompleteWithError error: Error?) {
        guard ended === task, metaInt > 0, let url = ended.originalRequest?.url else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [weak self] in
            if let self, ended === self.task { self.start(url) }
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard dataTask === task else { return }    // late data of the previous station
        var i = data.startIndex
        while i < data.endIndex {
            if audioLeft > 0 {
                let n = min(audioLeft, data.endIndex - i)
                i += n
                audioLeft -= n
            } else if metaLeft < 0 {
                let length = Int(data[i]) * 16
                i += 1
                metaLeft = length
                block = Data()
                if length == 0 {
                    audioLeft = metaInt
                    metaLeft = -1
                }
            } else {
                let n = min(metaLeft, data.endIndex - i)
                block.append(data[i..<(i + n)])
                i += n
                metaLeft -= n
                if metaLeft == 0 {
                    onTitle?(block)
                    audioLeft = metaInt
                    metaLeft = -1
                }
            }
        }
    }
}
