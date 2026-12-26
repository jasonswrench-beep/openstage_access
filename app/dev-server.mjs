// SPDX-License-Identifier: Apache-2.0
// Shows the window in a browser on this computer, with the real checks and repairs behind it, without building the
// program. node dev-server.mjs [file or folder to choose] [port]   (or `npm run preview`, which builds the page first)
// The file boxes are played by the file or folder named (by default the repository's samples/, never committed).
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const web = join(here, "web");
const chosen = resolve(process.argv[2] ?? join(here, "../samples"));
const port = Number(process.argv[3] ?? 5190);
const out = join(here, "../samples/saved");
mkdirSync(out, { recursive: true });

const engine = spawn("cargo", ["run", "--quiet", "--example", "preview", "--", chosen, out], { cwd: join(here, "../core"), stdio: ["pipe", "pipe", "inherit"] });
engine.on("exit", (code) => process.exit(code ?? 1));
const waiting = [];
createInterface({ input: engine.stdout }).on("line", (line) => waiting.shift()?.(line));
// One call at a time, answered in the order they are asked.
const ask = (name, args) => new Promise((done) => (waiting.push(done), engine.stdin.write(`${JSON.stringify({ name, args })}\n`)));

const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml" };
const server = createServer(async (req, res) => {
  // Another website open in the same browser must not reach the files behind this page.
  const own = `127.0.0.1:${server.address().port}`;
  if (req.headers.host !== own || (req.headers.origin && req.headers.origin !== `http://${own}`)) return res.writeHead(403).end();
  const path = new URL(req.url, `http://${own}`).pathname;
  if (req.method === "POST" && path.startsWith("/call/")) {
    let body = "";
    for await (const chunk of req) body += chunk;
    return res.writeHead(200, { "content-type": "application/json" }).end(await ask(path.slice(6), JSON.parse(body || "{}")));
  }
  const name = path === "/" ? "index.html" : path.slice(1);
  if (!/^[\w-]+\.\w+$/.test(name)) return res.writeHead(404).end();
  try {
    res.writeHead(200, { "content-type": types[extname(name)] ?? "application/octet-stream", "cache-control": "no-store" }).end(await readFile(join(web, name)));
  } catch {
    res.writeHead(404).end();
  }
});
server.listen(port, "127.0.0.1", () => console.log(`OpenStage Access preview: http://127.0.0.1:${server.address().port}/`));
