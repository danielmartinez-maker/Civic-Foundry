// The thread that plays ticks, and those that help it, started by `src/ticks.rs`. They share the
// module and its memory.
import start, { failToHelp, help, play } from "./threads/prism_web.js";

onmessage = async ({ data: [module, memory, helpers] }) => {
  try {
    await start({ module_or_path: module, memory });
  } catch (error) {
    postMessage(String(error));
    return;
  }
  if (helpers !== undefined) {
    try {
      // Waits for work in the shared memory, not for messages.
      help(helpers);
    } catch (error) {
      failToHelp(helpers);
      throw error;
    }
    close();
    return;
  }
  onmessage = ({ data }) => postMessage(play(data));
  postMessage("ready");
};
