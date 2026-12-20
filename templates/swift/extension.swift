/// __NAME__ for Volant, started from `tools/new-extension.py`. It shows the text you type with its
/// character and word counts, without reading any website.
///
/// To read a website, list its host in manifest.json's `hosts`. Volant then runs the module twice:
/// `plan`, where you return `Reply.fetch` with the URLs to read, and `render`, which receives their
/// responses in the request (read them with `request.string(_:)` or from `request.raw`). Rows are
/// `Item`s with a title, an optional subtitle and an optional URL. See `Sources/VolantKit/Kit.swift`
/// and Volant's network extensions docs.
import VolantKit

public let prompt = "Type some text to count it."

/// One row for the typed text with its counts, or a prompt when nothing is typed.
public func respond(_ request: Request) -> Reply {
    let text = trimmed(request.query)
    if text.isEmpty { return .message(prompt) }
    let counts = "\(text.count) characters · \(wordCount(text)) words"
    return .items([Item(title: text, subtitle: counts)])
}

/// Counts runs of characters that aren't whitespace.
func wordCount(_ text: String) -> Int {
    var count = 0
    var inWord = false
    for character in text {
        let isSpace = character == " " || character == "\n" || character == "\t" || character == "\r"
        if !isSpace && !inWord { count += 1 }
        inWord = !isSpace
    }
    return count
}

/// Removes leading and trailing spaces, tabs and newlines.
func trimmed(_ text: String) -> String {
    var bytes = Array(text.utf8)
    let spaces: [UInt8] = [32, 9, 10, 13]
    while let first = bytes.first, spaces.contains(first) { bytes.removeFirst() }
    while let last = bytes.last, spaces.contains(last) { bytes.removeLast() }
    return String(decoding: bytes, as: UTF8.self)
}
