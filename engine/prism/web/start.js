/** Whether the browser lets this page share as much memory with a thread as the game may need. */
function canShare() {
  try {
    // Without this, the page could make such memory but not send it to a thread.
    if (typeof SharedArrayBuffer === "undefined") return false;
    new WebAssembly.Memory({ initial: 1, maximum: 65536, shared: true });
    return true;
  } catch {
    return false;
  }
}

async function open(folder) {
  const { default: start } = await import(`${folder}/prism_web.js`);
  await start({
    module_or_path: new URL(`${folder}/prism_web_bg.wasm`, import.meta.url),
  });
}

if (canShare()) {
  try {
    await open("./threads");
  } catch (error) {
    console.warn("The game goes on without a thread for ticks.", error);
    await open(".");
  }
} else {
  await open(".");
}
