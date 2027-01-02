/** Keeps the app as tall as the part of the window that shows: on a phone the keyboard covers the rest. */

/** The name of the CSS variable that holds the app's height (`app.css` gives `#app.fill` this height). */
const APP_HEIGHT_VARIABLE = "--app-height";

/**
 * The height the app may take, in whole CSS pixels: the visible height at
 * scale 1, so the keyboard shortens the app and a pinch (which makes the
 * visible part smaller and its scale larger) does not.
 */
export function appHeight(visual: { height: number; scale: number }): number {
  return Math.floor(visual.height * visual.scale);
}

/**
 * Sets `--app-height` on the document now and whenever the visible part of
 * `w` changes size. While the app fills the window (`#app.fill`) and is not
 * zoomed, it also scrolls the window back to its top: iOS scrolls the page
 * up to show a focused box above the keyboard, which the shorter app no
 * longer needs. Does nothing where the webview has no `visualViewport`.
 */
export function followViewport(w: Window): void {
  const visual = w.visualViewport;
  if (!visual) return;
  const fit = () => {
    w.document.documentElement.style.setProperty(APP_HEIGHT_VARIABLE, `${appHeight(visual)}px`);
    if (visual.scale === 1 && w.document.querySelector("#app.fill")) w.scrollTo(0, 0);
  };
  visual.addEventListener("resize", fit);
  fit();
}
