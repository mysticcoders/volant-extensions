/// A small kit for Volant list extensions in Embedded Swift (ABI 1).
///
/// A list extension receives a JSON request and returns a JSON reply. Write a function
/// `respond(_ request: Request) -> Reply` and the module's `run` export hands it each request. With
/// network hosts in the manifest, Volant runs the module twice: `plan` returns `Reply.fetch` with URLs,
/// then `render` reads their responses from the raw request. The module never touches the network.
///
/// Embedded Swift has no Foundation, so the kit reads the request's top-level string fields and writes
/// the reply itself. `Request.string(_:)` reads any other top-level string field Volant sends.
public struct Request {
    /// The request's JSON, as Volant sent it.
    public let raw: [UInt8]

    public init(_ raw: [UInt8]) { self.raw = raw }

    /// What the owner typed after the extension's keyword.
    public var query: String { string("query") ?? "" }

    /// `plan` or `render`.
    public var phase: String { string("phase") ?? "" }

    /// A top-level string field, with its escapes decoded, or nil when it is missing or not a string.
    public func string(_ name: String) -> String? {
        let key = Array("\"\(name)\"".utf8)
        var index = 0
        var depth = 0
        while index < raw.count {
            let byte = raw[index]
            if byte == quote {
                if depth == 1 && raw[index...].starts(with: key) {
                    var cursor = index + key.count
                    while cursor < raw.count, isSpace(raw[cursor]) || raw[cursor] == colon { cursor += 1 }
                    guard cursor < raw.count, raw[cursor] == quote else { return nil }
                    return decodeString(raw, from: cursor + 1)?.value
                }
                guard let skipped = decodeString(raw, from: index + 1) else { return nil }
                index = skipped.end
                continue
            }
            if byte == openBrace || byte == openBracket { depth += 1 }
            if byte == closeBrace || byte == closeBracket { depth -= 1 }
            index += 1
        }
        return nil
    }
}

/// One row in the launcher.
public struct Item {
    public var title: String
    public var subtitle: String?
    public var url: String?

    public init(title: String, subtitle: String? = nil, url: String? = nil) {
        self.title = title
        self.subtitle = subtitle
        self.url = url
    }

    /// The row as the JSON object Volant reads.
    func encoded() -> String {
        var fields = ["\"title\":\(jsonString(title))"]
        if let subtitle { fields.append("\"subtitle\":\(jsonString(subtitle))") }
        if let url { fields.append("\"url\":\(jsonString(url))") }
        return "{" + fields.joined(separator: ",") + "}"
    }
}

/// What the extension returns for a request.
public enum Reply {
    /// Rows to show.
    case items([Item])
    /// URLs to fetch from `plan`; Volant then renders with their responses.
    case fetch([String])

    /// A single row with only a title, such as a prompt.
    public static func message(_ title: String) -> Reply { .items([Item(title: title)]) }

    /// The JSON Volant reads. An empty list of rows becomes a row saying so.
    public func encoded() -> String {
        switch self {
        case .items(let items):
            let rows = items.isEmpty ? [Item(title: "No results")] : items
            return "{\"items\":[" + rows.map { $0.encoded() }.joined(separator: ",") + "]}"
        case .fetch(let urls):
            return "{\"fetch\":[" + urls.map { jsonString($0) }.joined(separator: ",") + "]}"
        }
    }
}

/// Decodes the request, calls the handler, and encodes its reply. Input that isn't a JSON object
/// becomes a single row explaining it, so the launcher always has something to show.
public func handle(_ input: [UInt8], _ handler: (Request) -> Reply) -> String {
    guard input.first(where: { !isSpace($0) }) == openBrace else {
        return Reply.message("Volant sent a request this extension does not understand").encoded()
    }
    return handler(Request(input)).encoded()
}

/// Encodes text as a JSON string literal.
public func jsonString(_ text: String) -> String {
    let hex = Array("0123456789abcdef".utf8)
    var out: [UInt8] = [quote]
    for byte in text.utf8 {
        switch byte {
        case quote: out += [backslash, quote]
        case backslash: out += [backslash, backslash]
        case 10: out += [backslash, UInt8(ascii: "n")]
        case 13: out += [backslash, UInt8(ascii: "r")]
        case 9: out += [backslash, UInt8(ascii: "t")]
        case 0..<32: out += Array("\\u00".utf8) + [hex[Int(byte >> 4)], hex[Int(byte & 15)]]
        default: out.append(byte)
        }
    }
    out.append(quote)
    return String(decoding: out, as: UTF8.self)
}

let quote = UInt8(ascii: "\"")
let backslash = UInt8(ascii: "\\")
let colon = UInt8(ascii: ":")
let openBrace = UInt8(ascii: "{")
let closeBrace = UInt8(ascii: "}")
let openBracket = UInt8(ascii: "[")
let closeBracket = UInt8(ascii: "]")

/// Whether a byte is JSON whitespace.
func isSpace(_ byte: UInt8) -> Bool { byte == 32 || byte == 9 || byte == 10 || byte == 13 }

/// Decodes a JSON string body that starts after its opening quote, including `\uXXXX` escapes and
/// surrogate pairs; returns the text and the index after the closing quote.
func decodeString(_ json: [UInt8], from start: Int) -> (value: String, end: Int)? {
    var out: [UInt8] = []
    var index = start
    var pendingHigh: UInt32? = nil
    while index < json.count {
        let byte = json[index]
        if byte == quote { return (String(decoding: out, as: UTF8.self), index + 1) }
        if byte != backslash { out.append(byte); index += 1; continue }
        guard index + 1 < json.count else { return nil }
        let escape = json[index + 1]
        index += 2
        switch escape {
        case UInt8(ascii: "n"): out.append(10)
        case UInt8(ascii: "t"): out.append(9)
        case UInt8(ascii: "r"): out.append(13)
        case UInt8(ascii: "b"): out.append(8)
        case UInt8(ascii: "f"): out.append(12)
        case UInt8(ascii: "u"):
            guard index + 4 <= json.count, let unit = hexValue(json[index..<index + 4]) else { return nil }
            index += 4
            if unit >= 0xD800 && unit < 0xDC00 { pendingHigh = unit; continue }
            var scalar = unit
            if let high = pendingHigh, unit >= 0xDC00 && unit < 0xE000 {
                scalar = 0x10000 + ((high - 0xD800) << 10) + (unit - 0xDC00)
            }
            pendingHigh = nil
            out += Array(String(Character(Unicode.Scalar(scalar) ?? "\u{FFFD}")).utf8)
        default: out.append(escape)
        }
    }
    return nil
}

/// Parses four hex digits.
func hexValue(_ digits: ArraySlice<UInt8>) -> UInt32? {
    var value: UInt32 = 0
    for digit in digits {
        let nibble: UInt8
        switch digit {
        case 48...57: nibble = digit - 48
        case 65...70: nibble = digit - 55
        case 97...102: nibble = digit - 87
        default: return nil
        }
        value = value << 4 | UInt32(nibble)
    }
    return value
}

#if arch(wasm32)
/// Reserves `byteCount` bytes for Volant to write the request into. Each run gets a fresh instance,
/// so nothing is freed.
@_cdecl("alloc")
public func alloc(_ byteCount: Int32) -> UnsafeMutableRawPointer {
    UnsafeMutableRawPointer.allocate(byteCount: max(Int(byteCount), 1), alignment: 1)
}

/// Copies the reply into a record Volant reads: a little-endian u32 length, then the UTF-8 bytes.
public func record(_ reply: String) -> UnsafeRawPointer {
    let body = Array(reply.utf8)
    let record = UnsafeMutableRawPointer.allocate(byteCount: 4 + body.count, alignment: 4)
    record.storeBytes(of: UInt32(body.count).littleEndian, as: UInt32.self)
    body.withUnsafeBytes { record.advanced(by: 4).copyMemory(from: $0.baseAddress!, byteCount: body.count) }
    return UnsafeRawPointer(record)
}

/// Stands in for WASI's `random_get`, which the linker reroutes here (`--wrap` in Package.swift).
/// ABI 1 allows no WASI imports. Embedded Swift and wasi-libc only use these bytes to seed hashing and
/// the stack guard, and each run gets a fresh instance, so fixed bytes are safe here.
@_cdecl("__wrap___imported_wasi_snapshot_preview1_random_get")
public func randomGet(_ buffer: Int32, _ count: Int32) -> Int32 {
    guard let pointer = UnsafeMutableRawPointer(bitPattern: Int(buffer)) else { return 0 }
    for offset in 0..<Int(count) {
        pointer.storeBytes(of: UInt8(truncatingIfNeeded: offset &* 151 &+ 7), toByteOffset: offset, as: UInt8.self)
    }
    return 0
}
#endif
