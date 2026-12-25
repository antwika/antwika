// Lets the page's workers share memory, and so work on a tick on several
// threads (D-480). A browser allows it only on a page whose answers carry
// the two headers below, which GitHub Pages cannot be told to send: this
// service worker puts them on. It keeps nothing: every answer is the
// server's own.
addEventListener("install", () => skipWaiting());
addEventListener("activate", (event) => event.waitUntil(clients.claim()));

const fetched = async (request) => {
  const answer = await fetch(request);
  // One the page may not look into goes on as it is.
  if (answer.status === 0) return answer;
  const headers = new Headers(answer.headers);
  headers.set("Cross-Origin-Opener-Policy", "same-origin");
  headers.set("Cross-Origin-Embedder-Policy", "require-corp");
  const { status, statusText } = answer;
  const body = [204, 205, 304].includes(status) ? null : answer.body;
  return new Response(body, { status, statusText, headers });
};

addEventListener("fetch", (event) => {
  const { request } = event;
  const { origin, pathname } = new URL(request.url);
  // The wiki beside the page needs none of it.
  const wiki = new URL("wiki/", registration.scope).pathname;
  if (origin !== location.origin || pathname.startsWith(wiki)) return;
  if (request.cache === "only-if-cached" && request.mode !== "same-origin") return;
  event.respondWith(fetched(request));
});
