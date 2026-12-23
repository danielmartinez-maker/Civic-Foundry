import start from "./prism_web.js";

await start({
  module_or_path: new URL("./prism_web_bg.wasm", import.meta.url),
});
