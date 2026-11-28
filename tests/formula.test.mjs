// Unit tests for the explainer formula evaluator: node --experimental-strip-types tests/formula.test.mjs
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
// The package is CommonJS, so the module is copied as .mts for Node to load it as ESM.
const here = path.dirname(fileURLToPath(import.meta.url));
const copy = path.join(os.tmpdir(), `oscar-formula-${process.pid}.mts`);
fs.copyFileSync(path.join(here, "../app/src/lib/formula.ts"), copy);
const { evaluate } = await import(pathToFileURL(copy).href);
fs.rmSync(copy);

assert.equal(evaluate("1 + 2 * 3", {}), 7);
assert.equal(evaluate("(1 + 2) * 3", {}), 9);
assert.equal(evaluate("2 ^ 3 ^ 2", {}), 512);
assert.equal(evaluate("-a + b", { a: 2, b: 5 }), 3);
assert.equal(evaluate("p * (1 + r/100) ^ y", { p: 1000, r: 10, y: 2 }), 1210.0000000000002);
assert.equal(evaluate("max(a, 3, sqrt(16))", { a: 1 }), 4);
for (const bad of ["constructor", "a.b", "alert(1)", "toString(1)", "1 +", "(1", "x", "1;2", "__proto__"]) {
  assert.throws(() => evaluate(bad, { a: 1 }), `${bad} should fail`);
}
console.log("formula: all passed");
