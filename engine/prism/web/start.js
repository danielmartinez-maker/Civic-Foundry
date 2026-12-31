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

try {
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
} catch (error) {
  console.error("Civic Foundry could not start.", error);
  const status = document.createElement("p");
  status.setAttribute("role", "alert");
  status.textContent =
    "Civic Foundry could not start. Reopen or retry. If the problem persists, repair or reinstall the game without removing user data.";
  const retry = document.createElement("button");
  retry.type = "button";
  retry.textContent = "Retry";
  retry.addEventListener("click", () => location.reload());
  document.querySelector("#app").replaceChildren(status, retry);
}
