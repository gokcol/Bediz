import Foundation
import Vision
import CoreVideo

// Borrow the Rust buffers only for this synchronous, local Vision request.
// The caller owns width * height output bytes and keeps the source alive.
@_cdecl("bediz_foreground_mask")
public func bedizForegroundMask(_ pixels: UnsafePointer<UInt8>, _ width: Int32,
                                _ height: Int32, _ output: UnsafeMutablePointer<UInt8>) -> Bool {
    autoreleasepool {
        let w = Int(width), h = Int(height)
        guard w >= 16, h >= 16, w * h <= 32_000_000,
              let provider = CGDataProvider(data: Data(bytes: pixels, count: w*h*4) as CFData),
              let image = CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32,
                  bytesPerRow: w*4, space: CGColorSpaceCreateDeviceRGB(),
                  bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
                  provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
        else { return false }
        do {
            let handler = VNImageRequestHandler(cgImage: image)
            let request = VNGenerateForegroundInstanceMaskRequest()
            try handler.perform([request])
            guard let observation = request.results?.first, !observation.allInstances.isEmpty else { return false }
            let buffer = try observation.generateScaledMaskForImage(forInstances: observation.allInstances, from: handler)
            guard CVPixelBufferGetWidth(buffer) == w, CVPixelBufferGetHeight(buffer) == h,
                  CVPixelBufferGetPixelFormatType(buffer) == kCVPixelFormatType_OneComponent32Float,
                  CVPixelBufferLockBaseAddress(buffer, .readOnly) == kCVReturnSuccess else { return false }
            defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
            guard let base = CVPixelBufferGetBaseAddress(buffer) else { return false }
            let stride = CVPixelBufferGetBytesPerRow(buffer)
            for y in 0..<h {
                let line = base.advanced(by: y*stride).assumingMemoryBound(to: Float.self)
                for x in 0..<w { output[y*w+x] = line[x] >= 0.5 ? 1 : 0 }
            }
            return true
        } catch { return false }
    }
}
