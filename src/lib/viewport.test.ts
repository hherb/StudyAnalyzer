import { expect, test } from "vitest";
import { appHeight, followViewport } from "./viewport";

test("the keyboard takes its height off the app", () => expect(appHeight({ height: 490.4, scale: 1 })).toBe(490));

test("pinching in does not shrink the app", () => expect(appHeight({ height: 420, scale: 2 })).toBe(840));

/**
 * A window whose visible part is `visual`, with the app filling it or not: what `followViewport` sets
 * (`height`), how often it scrolled to the top (`scrolls`), and `resize`, which changes the visible part.
 */
function fakeWindow(visual: { height: number; scale: number }, fills: boolean) {
  const seen = { height: "", scrolls: 0, resize: (_next: { height: number; scale: number }) => {} };
  const w = {
    visualViewport: {
      ...visual,
      addEventListener(type: string, fit: () => void) {
        if (type !== "resize") return;
        seen.resize = (next) => {
          Object.assign(w.visualViewport, next);
          fit();
        };
      },
    },
    document: {
      documentElement: { style: { setProperty: (_name: string, value: string) => (seen.height = value) } },
      querySelector: (selector: string) => (fills && selector === "#app.fill" ? {} : null),
    },
    scrollTo: () => seen.scrolls++,
  };
  return { w: w as unknown as Window, seen };
}

test("followViewport sets the height now and at each resize, and scrolls a filling app back to its top", () => {
  const { w, seen } = fakeWindow({ height: 800, scale: 1 }, true);
  followViewport(w);
  expect([seen.height, seen.scrolls]).toEqual(["800px", 1]);
  seen.resize({ height: 490.4, scale: 1 });
  expect([seen.height, seen.scrolls]).toEqual(["490px", 2]);
});

test("followViewport leaves a zoomed page, and one the app does not fill, where it is scrolled", () => {
  const zoomed = fakeWindow({ height: 400, scale: 2 }, true);
  followViewport(zoomed.w);
  expect([zoomed.seen.height, zoomed.seen.scrolls]).toEqual(["800px", 0]);
  const start = fakeWindow({ height: 800, scale: 1 }, false);
  followViewport(start.w);
  expect([start.seen.height, start.seen.scrolls]).toEqual(["800px", 0]);
});

test("followViewport does nothing without a visualViewport", () => {
  expect(() => followViewport({ visualViewport: null } as unknown as Window)).not.toThrow();
});
