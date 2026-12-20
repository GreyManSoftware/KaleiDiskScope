import CryptoKit
import Network
import Security
import SwiftUI
import VisionKit

struct RemoteItem: Decodable {
  let id: Int, name: String, path: String, source: String, kind: Int, size: Int64, hidden: Bool,
    eligible: Bool
}

struct Invitation {
  let host: IPv4Address, port: NWEndpoint.Port, pin: String, token: String
  init(_ code: String) throws {
    let fields = code.trimmingCharacters(in: .whitespacesAndNewlines).components(separatedBy: "|")
    guard fields.count == 5, fields[0] == "KDS1", let ip = IPv4Address(fields[1]),
      let n = UInt16(fields[2]), n > 0, let port = NWEndpoint.Port(rawValue: n),
      fields.suffix(2).allSatisfy({ $0.count == 64 && $0.allSatisfy(\.isHexDigit) })
    else { throw Issue("Invalid pairing code.") }
    let b = ip.rawValue
    guard
      b[0] == 10 || (b[0] == 172 && (16...31).contains(b[1])) || (b[0] == 192 && b[1] == 168)
        || (b[0] == 100 && (64...127).contains(b[1])) || fields[1] == "127.0.0.1"
    else { throw Issue("Choose a private network address.") }
    host = ip
    self.port = port
    pin = fields[3]
    token = fields[4]
  }
  func browse() async throws -> [Entry] {
    let data = try await Transfer(self).run(action: "browse", ids: [])
    let results = try JSONDecoder().decode([RemoteItem].self, from: data)
    guard results.count <= 96,
      results.enumerated().allSatisfy({
        $0.offset == $0.element.id && (0...6).contains($0.element.kind) && $0.element.size >= 0
      })
    else { throw Issue("Invalid snapshot.") }
    return results.map {
      Entry(
        id: "remote-\($0.id)", name: $0.name, source: $0.source, path: $0.path, size: $0.size,
        kind: $0.kind, hidden: $0.hidden, eligible: $0.eligible, origin: .remote($0.id))
    }
  }
  func propose(_ ids: [Int]) async throws {
    struct Ack: Decodable { let accepted: Bool }
    let data = try await Transfer(self).run(action: "propose", ids: ids)
    guard try JSONDecoder().decode(Ack.self, from: data).accepted else {
      throw Issue("The computer declined this suggestion.")
    }
  }
}

// All state transitions, including cancellation and timeout, run on one queue.
private final class Transfer: @unchecked Sendable {
  private let connection: NWConnection, token: String
  private let queue = DispatchQueue(label: "KaleiDiskScope.pairing")
  private var pending: CheckedContinuation<Data, Error>?
  private let failure = Issue(
    "Couldn’t connect. Check Local Network access, the Wi-Fi or VPN connection, and the code’s expiry."
  )
  init(_ invite: Invitation) {
    let tls = NWProtocolTLS.Options()
    let pin = invite.pin
    sec_protocol_options_set_min_tls_protocol_version(tls.securityProtocolOptions, .TLSv13)
    sec_protocol_options_set_verify_block(
      tls.securityProtocolOptions,
      { _, trust, complete in
        let ref = sec_trust_copy_ref(trust).takeRetainedValue()
        guard let certs = SecTrustCopyCertificateChain(ref) as? [SecCertificate],
          let leaf = certs.first
        else {
          complete(false)
          return
        }
        let hash = SHA256.hash(data: SecCertificateCopyData(leaf) as Data).map {
          String(format: "%02x", $0)
        }.joined()
        complete(hash == pin)
      }, queue)
    connection = NWConnection(
      host: .ipv4(invite.host), port: invite.port, using: NWParameters(tls: tls))
    token = invite.token
  }
  func run(action: String, ids: [Int]) async throws -> Data {
    let data = try JSONSerialization.data(withJSONObject: [
      "token": token, "action": action, "ids": ids,
    ])
    let packet = withUnsafeBytes(of: UInt32(data.count).bigEndian) { Data($0) } + data
    return try await withCheckedThrowingContinuation { continuation in
      queue.async { [self] in
        pending = continuation
        connection.stateUpdateHandler = { [self] state in
          switch state {
          case .ready:
            connection.send(
              content: packet,
              completion: .contentProcessed { [self] err in
                if err != nil {
                  finish(nil)
                  return
                }
                read(4) { [self] header in
                  let n = header.reduce(0) { $0 * 256 + Int($1) }
                  guard (1...4_194_304).contains(n) else {
                    finish(nil)
                    return
                  }
                  read(n) { [self] in finish($0) }
                }
              })
          case .failed, .cancelled: finish(nil)
          default: break
          }
        }
        connection.start(queue: queue)
        queue.asyncAfter(deadline: .now() + 18) { [weak self] in self?.finish(nil) }
      }
    }
  }
  private func read(_ count: Int, then: @escaping (Data) -> Void) {
    connection.receive(minimumIncompleteLength: count, maximumLength: count) {
      [self] data, _, _, _ in
      guard let data, data.count == count else {
        finish(nil)
        return
      }
      then(data)
    }
  }
  private func finish(_ data: Data?) {
    guard let callback = pending else { return }
    pending = nil
    connection.stateUpdateHandler = nil
    connection.cancel()
    if let data { callback.resume(returning: data) } else { callback.resume(throwing: failure) }
  }
}

struct Scanner: UIViewControllerRepresentable {
  var found: (String) -> Void
  func makeCoordinator() -> Delegate { Delegate(found) }
  func makeUIViewController(context: Context) -> DataScannerViewController {
    let scanner = DataScannerViewController(
      recognizedDataTypes: [.barcode(symbologies: [.qr])], isHighlightingEnabled: true)
    scanner.delegate = context.coordinator
    try? scanner.startScanning()
    return scanner
  }
  func updateUIViewController(_ view: UIViewControllerType, context: Context) {}
  static func dismantleUIViewController(_ view: UIViewControllerType, coordinator: Delegate) {
    view.stopScanning()
  }
  final class Delegate: NSObject, DataScannerViewControllerDelegate {
    var callback: ((String) -> Void)?
    init(_ callback: @escaping (String) -> Void) { self.callback = callback }
    func dataScanner(
      _ scanner: DataScannerViewController, didAdd items: [RecognizedItem],
      allItems: [RecognizedItem]
    ) {
      for item in items {
        if case .barcode(let code) = item, let value = code.payloadStringValue,
          value.hasPrefix("KDS1|")
        {
          callback?(value)
          callback = nil
          scanner.stopScanning()
        }
      }
    }
  }
}
