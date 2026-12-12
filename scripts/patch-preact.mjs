// Make Preact compatible with Tauri's `freezePrototype` hardening.
//
// Preact vnodes carry an own enumerable `constructor: undefined` (a JSON-injection guard), and
// Preact's internal `assign()` copies vnodes with `target[key] = source[key]`. Once
// Object.prototype is frozen, assigning `constructor` on a plain object throws in strict mode
// ("Cannot assign to read only property 'constructor'"). We rewrite that single helper so the
// `constructor` key is defined with Object.defineProperty, which a frozen prototype allows.
// Behaviour is otherwise identical. The script fails loudly if Preact's code changes shape.
import { readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const dist = join(import.meta.dirname, "..", "node_modules", "preact", "dist");
const ASSIGN = /function (\w+)\((\w+),(\w+)\)\{for\(var (\w+) in \3\)\2\[\4\]=\3\[\4\];return \2\}/;
const MARKER = "/*deskwidgets:frozen-proto*/";

let patched = 0;
for (const file of readdirSync(dist).filter((f) => /\.(m?js)$/.test(f))) {
  const path = join(dist, file);
  const src = readFileSync(path, "utf8");
  if (src.includes(MARKER)) {
    patched++;
    continue;
  }
  const m = ASSIGN.exec(src);
  if (!m) {
    console.error(`patch-preact: assign() helper not found in ${file}; update scripts/patch-preact.mjs`);
    process.exit(1);
  }
  const [whole, name, target, source, key] = m;
  const replacement =
    `function ${name}(${target},${source}){${MARKER}for(var ${key} in ${source})` +
    `"constructor"===${key}?Object.defineProperty(${target},${key},{value:${source}[${key}],writable:!0,enumerable:!0,configurable:!0}):` +
    `${target}[${key}]=${source}[${key}];return ${target}}`;
  writeFileSync(path, src.replace(whole, replacement));
  patched++;
}
// Vite's pre-bundled copy must be rebuilt from the patched sources.
rmSync(join(import.meta.dirname, "..", "node_modules", ".vite"), { recursive: true, force: true });
console.log(`patch-preact: ${patched} file(s) compatible with frozen prototypes`);
