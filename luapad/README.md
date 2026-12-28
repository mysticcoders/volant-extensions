# Lua Scratchpad

Runs [Lua](https://www.lua.org) as you type it: `lua 2^10 / 3`. Each value returned and each `print` is a row;
Return copies it. An expression needs no `return`, and a table returned alone gives a row for each entry.

The text you copied is there to work on:

| Name | Holds |
|---|---|
| `text` | the clipboard's text, up to 64 KB |
| `lines` | its lines |
| `words` | its words |
| `now` | the time, in seconds since 1970 |

For example, `text:gsub("%s+", " ")` tidies spaces, and `#words` counts words. With the field empty it lists
examples. It works offline, reads the clipboard only when you run it, and stores nothing.

The interpreter is `lua` from [Blood](https://github.com/anomalyco/blood)'s own repository, a Lua 5.1 written in
Blood, so there is no C in the module.

## Limits

- **Runaway scripts** stop with a message after 30 million steps, 7 MB of Lua memory, 50,000 tables or 100
  nested calls. The slowest took about 0.2 seconds on an M4 Max.
- **Memory isn't reclaimed during a run**, so adding to a string thousands of times runs out; collect the parts in
  a table and use `table.concat`.
- **No outside world:** `io`, `os`, `require`, `load`, `loadstring` and `debug` don't exist, and neither do
  coroutines. Nothing is kept between runs.
- **Rows:** the first 100 values.

Of 76 snippets compared with LuaJIT, all gave the same results apart from `loadstring`, which is left out, and
tables, which show their contents here instead of an address.

## Build

`./build.sh` tests it, builds `luapad.wasm` and pins its hash; see [Blood](../README.md#blood) in the main README.

## License

MIT. The module includes Blood's `lua` and standard library (MIT; see [`BLOOD-LICENSE`](BLOOD-LICENSE),
[`BLOOD-NOTICES.md`](BLOOD-NOTICES.md) and [`UNICODE-LICENSE`](UNICODE-LICENSE)) and may include wasi-libc
([`WASI-LIBC-LICENSE`](WASI-LIBC-LICENSE)). It is unofficial: not made or endorsed by the Lua project or Anomaly.
