import { describe, expect, test } from "vitest";
import { pageKeeper, type PageDraw } from "./pdfPages";

/** A keeper over fake drawings: what was drawn, cancelled, released and reported, and a way to end each drawing. */
function fake() {
  const drawn: number[] = [];
  const cancelled: number[] = [];
  const released: number[] = [];
  const failed: [number, unknown][] = [];
  const ends = new Map<number, { finish: () => void; fail: (e: unknown) => void }>();
  const draw = (n: number): PageDraw => {
    drawn.push(n);
    let finish!: () => void;
    let fail!: (e: unknown) => void;
    const done = new Promise<void>((resolve, reject) => {
      finish = resolve;
      fail = reject;
    });
    ends.set(n, { finish, fail });
    return {
      done,
      cancel: () => {
        cancelled.push(n);
        fail(new Error(`cancelled ${n}`));
      },
    };
  };
  const keeper = pageKeeper(
    draw,
    (n) => released.push(n),
    (n, e) => failed.push([n, e]),
  );
  return { keeper, drawn, cancelled, released, failed, ends };
}

/** Lets settled promises run their handlers. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("pageKeeper", () => {
  test("a page shown twice is drawn once", () => {
    const f = fake();
    f.keeper.show(3);
    f.keeper.show(3);
    expect(f.drawn).toEqual([3]);
  });

  test("a drawn page that is hidden is released once, and not cancelled", async () => {
    const f = fake();
    f.keeper.show(3);
    f.ends.get(3)!.finish();
    await settle();
    f.keeper.hide(3);
    f.keeper.hide(3);
    expect(f.released).toEqual([3]);
    expect(f.cancelled).toEqual([]);
  });

  test("a page hidden while it is drawn is cancelled and released, and that is no failure", async () => {
    const f = fake();
    f.keeper.show(3);
    f.keeper.hide(3);
    await settle();
    expect(f.cancelled).toEqual([3]);
    expect(f.released).toEqual([3]);
    expect(f.failed).toEqual([]);
  });

  test("a page shown again after it was hidden is drawn again", async () => {
    const f = fake();
    f.keeper.show(3);
    f.keeper.hide(3);
    await settle();
    f.keeper.show(3);
    expect(f.drawn).toEqual([3, 3]);
    // The first drawing's cancellation must not take the second one down.
    f.ends.get(3)!.finish();
    await settle();
    f.keeper.hide(3);
    expect(f.released).toEqual([3, 3]);
    expect(f.failed).toEqual([]);
  });

  test("a drawing that fails is reported once with its page, released, and can be shown again", async () => {
    const f = fake();
    const why = new Error("bad page");
    f.keeper.show(7);
    f.ends.get(7)!.fail(why);
    await settle();
    expect(f.failed).toEqual([[7, why]]);
    expect(f.released).toEqual([7]);
    f.keeper.show(7);
    expect(f.drawn).toEqual([7, 7]);
  });

  test("close cancels what is being drawn, releases every page, and a late failure is silent", async () => {
    const f = fake();
    f.keeper.show(1);
    f.keeper.show(2);
    f.ends.get(1)!.finish();
    await settle();
    f.keeper.close();
    await settle();
    expect(f.cancelled).toEqual([2]);
    expect(f.released.sort()).toEqual([1, 2]);
    expect(f.failed).toEqual([]);
    f.keeper.show(5);
    expect(f.drawn).toEqual([1, 2]);
  });

  test("300 pages scrolled past leave only the last one drawn", async () => {
    const f = fake();
    for (let n = 1; n <= 300; n++) {
      f.keeper.show(n);
      if (n > 1) f.keeper.hide(n - 1);
    }
    await settle();
    expect(f.drawn).toHaveLength(300);
    expect(f.released).toHaveLength(299);
    expect(f.released).not.toContain(300);
    expect(f.failed).toEqual([]);
  });
});
