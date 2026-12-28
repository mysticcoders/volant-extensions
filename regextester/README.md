# Regex Tester

Finds a regular expression in the text you copied, as you type it: `regex (\w+)@(\w+)`. Each match is a row with
its line and groups, by name when they have one. The first row counts the matches and copies them all, one per
line; Return on any other copies that match.

It works offline, reads the clipboard's text (up to 64 KB) only when you run it, and stores nothing.

## Patterns

Patterns are Perl-compatible: lookahead and lookbehind, backreferences, named groups, atomic groups and
possessive repeats all work, and `\w`, `\d` and `\p{…}` know Unicode. As typed, `^` and `$` match at each line.
Write `/pattern/flags` to choose the flags instead: `i` ignores case, `m` makes `^` and `$` match at each line,
`s` lets `.` match line breaks, and `x` ignores spaces in the pattern.

The engine is `regex` from [Blood](https://github.com/anomalyco/blood)'s own repository.

Of 58 patterns compared with Perl, 56 found the same matches. `\N` and conditional groups such as `(?(?=a)ab|b)`
aren't supported, and say so.

## Limits

- **Slow patterns:** one that backtracks too much, such as `(a+)+$`, stops with a message, in about 0.2 seconds
  on an M4 Max.
- **Matches:** counting stops at 10,000, and the first 99 or 100 get rows.

## Build

`./build.sh` tests it, builds `regextester.wasm` and pins its hash; see [Blood](../README.md#blood) in the main
README.

## License

MIT. The module includes Blood's `regex` and standard library (MIT; see [`BLOOD-LICENSE`](BLOOD-LICENSE),
[`BLOOD-NOTICES.md`](BLOOD-NOTICES.md) and [`UNICODE-LICENSE`](UNICODE-LICENSE)) and may include wasi-libc
([`WASI-LIBC-LICENSE`](WASI-LIBC-LICENSE)). It is unofficial: not made or endorsed by Anomaly.
