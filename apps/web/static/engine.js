// The page's worker (D-480): the engine runs here, off the thread the page
// draws on. Where the browser shares memory between workers (the page is
// cross-origin isolated, see sw.js), it runs on several threads: this
// script again, each a worker with the same module and memory, that helps
// for as long as the page is open.
//
// From the page: the bytes of an `Ask`. To the page: the bytes of a
// `Told`; the first says that the engine is there. An error reaches the
// page as the worker's own, and the page plays on without it.

// The threads that work on a tick, this one with them: one core is left to
// the page, and past MOST more of them help little.
const MOST = 6;
const threads = Math.min(MOST, (navigator.hardwareConcurrency || 2) - 1);

// What came before the engine was there.
const early = [];
let engine = null;

const tell = (told) => {
  if (told) postMessage(told, [told.buffer]);
};

const help = async ({ module, memory }) => {
  const made = await import("./threaded/antwika_web_worker.js");
  await made.default({ module_or_path: module, memory });
  made.help();
};

const threaded = async () => {
  const made = await import("./threaded/antwika_web_worker.js");
  await made.default();
  const [module, memory] = made.shared();
  for (let at = 1; at < threads; at += 1) {
    const helper = new Worker(import.meta.url, { type: "module" });
    // One that does not start is one fewer: the others do its work.
    helper.onerror = (event) => event.preventDefault();
    helper.postMessage({ module, memory });
  }
  return made;
};

const alone = async () => {
  const made = await import("./engine/antwika_web_worker.js");
  await made.default();
  return made;
};

const start = async () => {
  let made = null;
  if (self.crossOriginIsolated && threads > 1) {
    // Too old a browser for it, or no memory to share: one thread, then.
    made = await threaded().catch((error) => console.warn("one thread:", error));
  }
  made ??= await alone();
  tell(made.begin());
  engine = made;
  early.splice(0).forEach((ask) => tell(engine.hear(ask)));
};

onmessage = ({ data }) => {
  if (data.memory) help(data);
  else if (data === "start") start().catch((error) => setTimeout(() => { throw error; }));
  else if (engine) tell(engine.hear(data));
  else early.push(data);
};
