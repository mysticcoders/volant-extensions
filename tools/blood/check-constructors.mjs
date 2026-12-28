// Refuses a Blood module whose static constructors do anything. Blood exports them as
// `__wasm_call_ctors` for the host to call, but its `_start` doesn't call them and neither does Volant,
// so a module that relied on them would run half initialized.
//
// Usage: node check-constructors.mjs MODULE.wasm
import { readFileSync } from "node:fs";

const FUNCTION_KIND = 0, IMPORT_SECTION = 2, EXPORT_SECTION = 7, CODE_SECTION = 10;
const CONSTRUCTORS = "__wasm_call_ctors";
const EMPTY_BODY = "0,11";

/** The bytes of the function a module exports as `wanted`, or undefined when it exports none. */
function exportedBody(bytes, wanted) {
  let position = 8, imported = 0, index;
  const number = () => {
    let value = 0, shift = 0, byte;
    do { byte = bytes[position++]; value += (byte & 127) * 2 ** shift; shift += 7; } while (byte & 128);
    return value;
  };
  const text = () => { const length = number(); position += length; return bytes.subarray(position - length, position).toString(); };
  while (position < bytes.length) {
    const section = bytes[position++], length = number(), end = position + length;
    if (section === IMPORT_SECTION) {
      for (let count = number(); count > 0; count--) {
        text(); text();
        if (bytes[position++] !== FUNCTION_KIND) throw new Error("The module imports something other than functions");
        number(); imported++;
      }
    } else if (section === EXPORT_SECTION) {
      for (let count = number(); count > 0; count--) {
        const name = text(), kind = bytes[position++], target = number();
        if (name === wanted && kind === FUNCTION_KIND) index = target;
      }
    } else if (section === CODE_SECTION && index !== undefined) {
      number();
      for (let skip = index - imported; skip > 0; skip--) { const size = number(); position += size; }
      const size = number();
      return bytes.subarray(position, position + size);
    }
    position = end;
  }
}

const body = exportedBody(readFileSync(process.argv[2]), CONSTRUCTORS);
if (body && body.join() !== EMPTY_BODY) {
  console.error(`${process.argv[2]} has static constructors, which Volant never runs`);
  process.exit(1);
}
