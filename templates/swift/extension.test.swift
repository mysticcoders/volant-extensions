import Foundation
import Testing
import VolantKit
@testable import Extension

/// Runs the handler on a request object the way Volant would, and parses the reply's rows.
func rows(_ request: [String: Any]) throws -> [[String: Any]] {
    let input = Array(try JSONSerialization.data(withJSONObject: request))
    let reply = try JSONSerialization.jsonObject(with: Data(handle(input, respond).utf8)) as? [String: Any]
    return try #require(reply?["items"] as? [[String: Any]])
}

@Test func countsTheTypedText() throws {
    let row = try rows(["phase": "render", "query": " hello wide world ", "now": 0])[0]
    #expect(row["title"] as? String == "hello wide world")
    #expect(row["subtitle"] as? String == "16 characters · 3 words")
}

@Test func asksForTextWhenNothingIsTyped() throws {
    #expect(try rows(["phase": "render", "query": "", "now": 0])[0]["title"] as? String == prompt)
}

@Test func countsCharactersAsPeopleSeeThem() throws {
    let row = try rows(["phase": "render", "query": "naïve \"café\" 👩‍👩‍👧", "now": 0])[0]
    #expect(row["title"] as? String == "naïve \"café\" 👩‍👩‍👧")
    #expect(row["subtitle"] as? String == "14 characters · 3 words")
}
