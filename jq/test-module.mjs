// Runs the committed jq.wasm the way Volant does, one fresh instance per request with the request on
// stdin and the reply on stdout, and checks the rows. It needs only Node, so CI tests the exact module
// that ships without the Blood toolchain.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { closeSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { WASI } from "node:wasi";

const MAXIMUM_REPLY = 256 * 1024;
const here = (name) => new URL(name, import.meta.url);
const manifest = JSON.parse(readFileSync(here("manifest.json")));
const bytes = readFileSync(here(manifest.module));
assert.equal(createHash("sha256").update(bytes).digest("hex"), manifest.sha256, "manifest.json has a stale sha256; run ./build.sh and commit it");
const module = new WebAssembly.Module(bytes);
const folder = mkdtempSync(join(tmpdir(), "volant-jq-"));

let requests = 0;

/** The rows for a filter typed over copied text. */
function rows(query, clipboard) {
  requests++;
  const input = join(folder, "request"), output = join(folder, "reply");
  writeFileSync(input, JSON.stringify({ phase: "render", query, clipboard, now: 1798000000, units: "us", preferences: {} }));
  const stdin = openSync(input, "r"), stdout = openSync(output, "w");
  const wasi = new WASI({ version: "preview1", stdin, stdout, returnOnExit: true });
  const status = wasi.start(new WebAssembly.Instance(module, wasi.getImportObject()));
  closeSync(stdin); closeSync(stdout);
  assert.equal(status, 0);
  const reply = readFileSync(output);
  assert.ok(reply.length <= MAXIMUM_REPLY, `reply is ${reply.length} bytes`);
  const { items } = JSON.parse(reply);
  assert.ok(items.length >= 1 && items.length <= 101);
  return items;
}

try {
  const people = JSON.stringify([{ name: "Ada", born: 1815 }, { name: "Zoë", born: 1990 }]);
  assert.deepEqual(rows(".[] | select(.born > 1900) | .name", people), [{ title: "Zoë", subtitle: "1 of 1", copy: { text: "Zoë", title: "Copy Value" } }]);
  assert.equal(rows("map(.born) | add", people)[0].title, "3805");
  assert.equal(rows("", people)[1].subtitle, ".[1]");
  assert.match(rows(".[] | foo(", people)[0].title, /isn't complete/);
  assert.match(rows(".", "not json")[0].title, /isn't valid JSON/);
  assert.match(rows(".", undefined)[0].title, /^Copy some JSON/);
  const large = JSON.stringify(Array.from({ length: 1100 }, (_, id) => ({ id, name: `person "${id}"`, tags: ["a", "b"] })));
  assert.equal(rows("group_by(.id % 7) | map(length) | add", large)[0].title, "1100");
  assert.ok(rows(".[]", large).length === 100);
  assert.equal(rows("def f($n): if $n == 0 then 0 else 1 + f($n - 1) end; f(50)", "null")[0].title, "50");
  assert.match(rows("def f: 1 + f; f", "null")[0].title, /stopped with an error/);
  assert.match(rows("[limit(20000; repeat(\"\\\"\"))] | join(\"\")", "null")[0].title, /…$/);
  console.log(`${manifest.module}: ${bytes.length} bytes, ran ${requests} requests`);
} finally {
  rmSync(folder, { recursive: true });
}
