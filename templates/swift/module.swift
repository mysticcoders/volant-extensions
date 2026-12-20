// The module's `run` export: Volant calls `alloc` for the request, then `run` with its JSON, and reads
// the length-prefixed reply. `alloc` lives in VolantKit. Only the WebAssembly build has exports; on
// this machine the target builds as an empty program so `swift test` can build the package.
#if arch(wasm32)
import Extension
import VolantKit

/// Hands one request to `respond` and returns the reply's record.
@_cdecl("run")
public func run(_ pointer: UnsafeRawPointer, _ byteCount: Int32) -> UnsafeRawPointer {
    record(handle(Array(UnsafeRawBufferPointer(start: pointer, count: Int(byteCount))), respond))
}
#endif
