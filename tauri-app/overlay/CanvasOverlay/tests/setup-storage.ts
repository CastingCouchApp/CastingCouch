// Node >= 25 exposes an experimental global `localStorage` that is undefined
// without --localstorage-file and shadows jsdom's Storage. Restore jsdom's.
const dom = (globalThis as { jsdom?: { window: Window } }).jsdom;
if (dom && !globalThis.localStorage) {
  Object.defineProperty(globalThis, "localStorage", {
    value: dom.window.localStorage,
    configurable: true,
  });
}
