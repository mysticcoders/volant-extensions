# jq

Runs [jq](https://jqlang.org) filters on the JSON you copied, from the launcher: `jq .items[].name`.
Results update as you pause typing, one row per value; Return copies a value, with strings unquoted as
`jq -r` prints them. With no filter it lists the top-level values, each with the path that selects it.
Text with one JSON document per line works too.

It works offline. Volant sends the clipboard's text, up to 64 KB, only when you run it, and the
extension never stores it.

The extension is written in [Blood](https://github.com/anomalyco/blood) and is a Volant **ABI 2** module: a
restricted WASI command that reads the request JSON on stdin and writes the reply on stdout. jq itself is
`bjq`, the reimplementation of jq 1.8 in Blood's own repository, so there is no C in the module.

## Build

```sh
./build.sh          # test, build jq.wasm, pin its sha256 in manifest.json, and run it
./build.sh --check  # run the committed module on test requests and check its hash (needs only Node)
```

The first build downloads about 450 MB into `.toolchain/` at the repository root and checks it:
[`tools/blood/toolchain.sh`](../tools/blood/toolchain.sh) pins the Blood 0.0.25 compiler and wasi-sdk 35 by
SHA-256, and `build.sh` pins Blood's source by commit. Rebuilding on the same Mac, from any folder, gives
the same bytes.

- [`src/extension.blood`](src/extension.blood) turns a request into rows; its tests are beside it.
- [`engine.blood`](engine.blood) is added to `bjq` at build time. `bjq` exports only its whole command-line
  program, which makes a 2.8 MB module; calling its evaluator directly makes 1.9 MB, under Volant's 2 MiB limit.
- [`test-module.mjs`](test-module.mjs) runs the finished module the way Volant does.

## Limits

- **Rows:** the first 100 values. An endless filter such as `repeat(1)` stops there.
- **Memory:** a filter that needs more than the module's 16 MiB, such as `[range(100000000)]`, ends with an error.
- **Recursion:** functions you define may nest 60 calls deep, counting a filter argument as a call. Volant
  runs modules on a thread with a small stack; simple recursive functions were measured to reach 60 to 73
  there, and heavier ones about 26 before Volant reports "Maximum call stack size exceeded".
- **No outside world:** `$ENV` and `env` are empty, `now` is 0, times are UTC, and modules can't be imported.

On 79 filters covering jq's syntax, paths, regular expressions, dates and formats, every result matched
jq 1.8.2 except `env`, which is empty here on purpose.

## License

The extension is MIT. The module includes `bjq` and Blood's standard library (MIT, see
[`BLOOD-LICENSE`](BLOOD-LICENSE), with third-party notices in [`BLOOD-NOTICES.md`](BLOOD-NOTICES.md) and
[`UNICODE-LICENSE`](UNICODE-LICENSE)) and may include wasi-libc from wasi-sdk
([`WASI-LIBC-LICENSE`](WASI-LIBC-LICENSE)). It is unofficial: not made or endorsed by the jq project or Anomaly.
