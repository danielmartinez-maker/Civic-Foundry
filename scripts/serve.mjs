/**
 * Serves the build of the game in `dist` to this computer, on port 5173. Two headers let the page
 * share memory with the thread that plays ticks. Without them the game works too, but big cities
 * hold up the picture.
 */
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, relative, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const PORT = 5173;
const HEADERS = {
  "Cross-Origin-Opener-Policy": "same-origin",
  "Cross-Origin-Embedder-Policy": "require-corp",
  "Cache-Control": "no-cache",
};
const TYPES = {
  ".css": "text/css; charset=utf-8",
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".json": "application/json",
  ".png": "image/png",
  ".wasm": "application/wasm",
  ".woff2": "font/woff2",
};

/** The file that an address asks for, or `null` if it is not in the folder. */
function fileOf(folder, url) {
  try {
    const path = decodeURIComponent(url.split(/[?#]/)[0]);
    const file = resolve(
      folder,
      `.${path.endsWith("/") ? `${path}index.html` : path}`,
    );
    const inside = relative(folder, file);
    return inside.startsWith("..") ||
      file === folder ||
      inside.includes(`..${sep}`)
      ? null
      : file;
  } catch {
    return null;
  }
}

export function serve(folder, port) {
  const root = resolve(folder);
  const server = createServer(async (request, response) => {
    const file = fileOf(root, request.url);
    const body = file && (await readFile(file).catch(() => null));
    if (!body) {
      response.writeHead(404, HEADERS).end("not found");
      return;
    }
    const type = TYPES[extname(file)] ?? "application/octet-stream";
    response.writeHead(200, { ...HEADERS, "Content-Type": type }).end(body);
  });
  return new Promise((done, failed) => {
    server.on("error", failed);
    server.listen(port, "127.0.0.1", () => done(server));
  });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  await serve(fileURLToPath(new URL("../dist", import.meta.url)), PORT);
  console.log(`The game is at http://localhost:${PORT}`);
}
