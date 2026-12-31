// The thread that plays ticks, started by `src/ticks.rs`. It shares the module and its memory.
import start, { play } from "./threads/prism_web.js";

onmessage = async ({ data: [module, memory] }) => {
  try {
    await start({ module_or_path: module, memory });
  } catch (error) {
    postMessage(String(error));
    return;
  }
  onmessage = ({ data }) => postMessage(play(data));
  postMessage("ready");
};
