import { beforeEach, expect, test, vi } from "vitest";
import { AgreementScreen } from "./agreementScreen.svelte";
import type { AgreementView, CommandError, ReviewersView } from "./api";
import fixture from "./fixtures/ipc_contract.json";

vi.mock("@tauri-apps/plugin-log", () => ({ error: vi.fn(async () => {}) }));

/** The api calls the screen makes, each a fake set per test. */
const api = vi.hoisted(() => ({ reviewers: vi.fn(), agreement: vi.fn() }));
vi.mock("./api", async (original) => ({ ...(await original<typeof import("./api")>()), ...api }));

/** The reviewers, with one appraising, or with nobody chosen yet (`ask`). */
const reviewers = (ask: boolean) => ({ ...fixture.reviewers_view, ask }) as ReviewersView;
const notice = fixture.agreement_notice as AgreementView;
const report = fixture.agreement_report as AgreementView;

/** A promise and the calls that settle it. */
function deferred<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((yes, no) => ((resolve = yes), (reject = no)));
  return { promise, resolve, reject };
}

/** Lets every settled promise's handlers run. */
const settle = () => new Promise((done) => setTimeout(done));

/** A screen over the fakes, and the errors it showed; a read clears them, as the host does. */
function open() {
  const errors: CommandError[] = [];
  const screen = new AgreementScreen({ onread: () => (errors.length = 0), onerror: (e) => errors.push(e) });
  return { screen, errors };
}

beforeEach(() => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  api.reviewers.mockReset().mockResolvedValue(reviewers(false));
  api.agreement.mockReset().mockResolvedValue(notice);
});

test("the notice comes first, and only the reader's Open opens the report", async () => {
  const { screen } = open();
  void screen.start();
  await settle();
  expect([screen.view, screen.loading, screen.failed]).toEqual([notice, false, false]);
  expect(api.agreement.mock.calls).toEqual([[false]]);
  api.agreement.mockResolvedValue(report);
  await screen.load(true);
  expect(screen.view).toEqual(report);
  expect(api.agreement.mock.calls).toEqual([[false], [true]]);
});

test("nothing is read while the reader is asked who is appraising", async () => {
  api.reviewers.mockResolvedValue(reviewers(true));
  const { screen } = open();
  void screen.start();
  await settle();
  expect([screen.asking, screen.loading, screen.failed]).toEqual([true, false, false]);
  expect(api.agreement).not.toHaveBeenCalled();
  screen.chosen(reviewers(false));
  await settle();
  expect([screen.asking, screen.view]).toEqual([false, notice]);
});

test("the screen is loading until the report is there, not only until the reviewers are", async () => {
  const view = deferred<AgreementView>();
  api.agreement.mockReturnValue(view.promise);
  const { screen } = open();
  void screen.start();
  await settle();
  expect(api.agreement).toHaveBeenCalled();
  expect([screen.loading, screen.failed]).toEqual([true, false]);
  view.resolve(notice);
  await settle();
  expect(screen.loading).toBe(false);
});

test("the previous reviewer's report never shows for the one chosen since, whichever comes first", async () => {
  for (const staleFirst of [true, false]) {
    const [theirs, mine] = [deferred<AgreementView>(), deferred<AgreementView>()];
    api.agreement.mockReset().mockReturnValueOnce(theirs.promise).mockReturnValueOnce(mine.promise);
    const { screen } = open();
    void screen.start();
    await settle();
    screen.chosen(reviewers(false));
    await settle();
    if (staleFirst) {
      theirs.resolve(report);
      await settle();
      expect([screen.view, screen.loading]).toEqual([null, true]);
      mine.resolve(notice);
    } else {
      mine.resolve(notice);
      await settle();
      theirs.resolve(report);
    }
    await settle();
    expect([screen.view, screen.loading]).toEqual([notice, false]);
  }
});

test("choosing a reviewer drops the report shown at once", async () => {
  api.agreement.mockResolvedValue(report);
  const { screen } = open();
  void screen.start();
  await settle();
  expect(screen.view).toEqual(report);
  screen.choosing = true;
  expect(screen.asking).toBe(true);
  screen.chosen(reviewers(false));
  expect([screen.view, screen.asking]).toEqual([null, false]);
  await settle();
});

test("a failed read is shown and can be tried again, which clears the message and opens nothing by itself", async () => {
  const failure: CommandError = { kind: "internal", message: "damaged" };
  api.reviewers.mockRejectedValueOnce(failure);
  api.agreement.mockRejectedValueOnce(failure);
  const { screen, errors } = open();
  void screen.start();
  await settle();
  expect([errors, screen.failed]).toEqual([[failure], true]);
  void screen.retry();
  await settle();
  // The reviewers are there now; the view failed.
  expect([errors, screen.failed]).toEqual([[failure], true]);
  void screen.retry();
  await settle();
  expect([errors, screen.failed, screen.view]).toEqual([[], false, notice]);
  expect(api.agreement.mock.calls).toEqual([[false], [false]]);
});
