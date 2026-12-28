import AVFoundation
import EveryrustUI
import Vision
import VisionKit

/// The iOS part of the crate `everyrust_scan`: `EveryrustApp(plugins: [ScanPlugin()])`.
///
/// It needs `NSCameraUsageDescription` in `Info.plist`.
public struct ScanPlugin: Plugin {
    public init() {}

    public func register(in registry: PluginRegistry) {
        registry.call("everyrust_scan.scan") { (wanted: ScanCode) -> Code? in
            try await scan(wanted)
        }
    }
}

@MainActor
private func scan(_ wanted: ScanCode) async throws -> Code? {
    // Without this text, iOS stops the app when it asks the user.
    guard Bundle.main.object(forInfoDictionaryKey: "NSCameraUsageDescription") != nil
    else { throw NoReason() }
    // An iPhone XS or later, or an iPad with an A12 chip or later. Not the Simulator.
    guard DataScannerViewController.isSupported, let screen = PluginRegistry.screen
    else { throw PluginUnavailable() }
    // The scanner would open without a picture. This asks only the first time.
    guard await AVCaptureDevice.requestAccess(for: .video) else { throw PluginDenied() }
    // Allowed, but the camera can't be used now, such as because of Screen Time.
    guard DataScannerViewController.isAvailable else { throw PluginUnavailable() }
    return try await Scanning(formats: wanted.formats).run(on: screen)
}

/// Shows the scanner of VisionKit until it finds a code, or the user closes it.
@MainActor
private final class Scanning: NSObject, DataScannerViewControllerDelegate {
    private let formats: [String]
    private var shown: UINavigationController?
    private var scanner: DataScannerViewController?
    private var done: CheckedContinuation<Code?, any Error>?

    init(formats: [String]) {
        self.formats = formats.isEmpty ? allFormats : formats
        super.init()
    }

    func run(on screen: UIViewController) async throws -> Code? {
        let scanner = DataScannerViewController(
            recognizedDataTypes: [.barcode(symbologies: formats.flatMap(symbologies))])
        scanner.delegate = self
        // The scanner is only the camera. A screen above the app has a button to close it.
        scanner.navigationItem.leftBarButtonItem = UIBarButtonItem(
            barButtonSystemItem: .cancel, target: self, action: #selector(cancel))
        let shown = UINavigationController(rootViewController: scanner)
        shown.modalPresentationStyle = .fullScreen
        self.scanner = scanner
        self.shown = shown
        return try await withCheckedThrowingContinuation { done in
            self.done = done
            screen.present(shown, animated: true) {
                do {
                    try scanner.startScanning()
                } catch {
                    self.finish(.failure(problem(error)))
                }
            }
        }
    }

    func dataScanner(
        _ dataScanner: DataScannerViewController, didAdd addedItems: [RecognizedItem],
        allItems: [RecognizedItem]
    ) {
        for item in addedItems {
            guard case .barcode(let barcode) = item,
                let format = formatName(of: barcode.observation.symbology)
            else { continue }
            // A code with only bytes, and no text. As on Android, whose scanner has closed by then.
            guard let text = barcode.payloadStringValue else {
                finish(.failure(NoText()))
                return
            }
            finish(.success(Code(text: text, format: format)))
            return
        }
    }

    func dataScanner(
        _ dataScanner: DataScannerViewController,
        becameUnavailableWithError error: DataScannerViewController.ScanningUnavailable
    ) {
        finish(.failure(problem(error)))
    }

    @objc private func cancel() {
        finish(.success(nil))
    }

    private func finish(_ result: Result<Code?, any Error>) {
        guard let done else { return }
        self.done = nil
        scanner?.stopScanning()
        shown?.dismiss(animated: true)
        done.resume(with: result)
    }
}

private func problem(_ error: any Error) -> any Error {
    switch error as? DataScannerViewController.ScanningUnavailable {
    case .cameraRestricted?: PluginDenied()
    case .unsupported?: PluginUnavailable()
    default: error
    }
}

/// The names in Rust, which Android and browsers also read.
private let allFormats = [
    "qr", "aztec", "data_matrix", "pdf417", "ean13", "ean8", "upc_e", "code128", "code39",
    "code93", "codabar", "itf",
]

/// What Vision calls them. It reads a UPC-A code as EAN-13, with a 0 first.
private func symbologies(_ format: String) -> [VNBarcodeSymbology] {
    switch format {
    case "qr": [.qr]
    case "aztec": [.aztec]
    case "data_matrix": [.dataMatrix]
    case "pdf417": [.pdf417]
    case "ean13": [.ean13]
    case "ean8": [.ean8]
    case "upc_e": [.upce]
    case "code128": [.code128]
    case "code39": [.code39, .code39Checksum, .code39FullASCII, .code39FullASCIIChecksum]
    case "code93": [.code93, .code93i]
    case "codabar": [.codabar]
    case "itf": [.i2of5, .i2of5Checksum, .itf14]
    default: []
    }
}

private func formatName(of symbology: VNBarcodeSymbology) -> String? {
    allFormats.first { symbologies($0).contains(symbology) }
}

private struct NoReason: LocalizedError {
    var errorDescription: String? {
        "Info.plist needs NSCameraUsageDescription, which says what the camera is for"
    }
}

private struct NoText: LocalizedError {
    var errorDescription: String? { "this code has no text" }
}

// The same fields as in Rust.

private struct ScanCode: Decodable { let formats: [String] }

private struct Code: Encodable, Sendable {
    let text: String
    let format: String
}
