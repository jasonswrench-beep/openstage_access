// SPDX-License-Identifier: Apache-2.0
// Bundles the window's web side into web/: the script, and one style sheet: the suite's shared look first
// (src/openstage-ui.css, a copy of the master in the OpenStage Author repository) and then this program's own styles.
import { build } from "esbuild";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

process.chdir(fileURLToPath(new URL(".", import.meta.url)));
await build({
  entryPoints: ["src/main.ts"],
  bundle: true,
  format: "iife",
  target: "es2022",
  outfile: "web/main.js",
  logLevel: "warning",
  define: { __VERSION__: JSON.stringify(JSON.parse(readFileSync("package.json", "utf8")).version) },
});
writeFileSync("web/style.css", `${readFileSync("src/openstage-ui.css", "utf8")}\n\n/* ---- OpenStage Access ---- */\n${readFileSync("src/app.css", "utf8")}`);
console.log("Built web/main.js and web/style.css");
