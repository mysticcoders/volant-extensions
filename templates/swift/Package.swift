// swift-tools-version: 6.0
// __NAME__ for Volant. `swift test` runs the tests on this machine; build.sh builds the extension with
// Embedded Swift for WebAssembly as `__FOLDER__.wasm`, an ABI 1 module that exports only `memory`,
// `alloc` and `run` and imports nothing.
import PackageDescription

let wasm = BuildSettingCondition.when(platforms: [.wasi])

let package = Package(
    name: "__FOLDER__",
    targets: [
        .target(name: "VolantKit"),
        .target(name: "Extension", dependencies: ["VolantKit"]),
        .executableTarget(
            name: "Module",
            dependencies: ["Extension", "VolantKit"],
            linkerSettings: [.unsafeFlags([
                "-Xclang-linker", "-mexec-model=reactor",
                "-Xlinker", "--max-memory=16777216",
                "-Xlinker", "--export=alloc",
                "-Xlinker", "--export=run",
                "-Xlinker", "--strip-all",
                "-Xlinker", "-lswiftUnicodeDataTables",
                "-Xlinker", "--wrap=__imported_wasi_snapshot_preview1_random_get",
            ], wasm)]
        ),
        .testTarget(name: "ExtensionTests", dependencies: ["Extension", "VolantKit"]),
    ]
)
