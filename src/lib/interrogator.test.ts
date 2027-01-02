import { describe, expect, test } from "vitest";
import type { ConversationView, ProviderInfo, TurnView } from "./api";
import {
  CREATED_AT_FORMAT,
  conversationCaption,
  earlierLabel,
  afterDownloadPress,
  embedderPrompt,
  keyStatus,
  mobileDataPrompt,
  modelChoices,
  parseContextTokens,
  parseSqliteUtc,
  turnCaption,
} from "./interrogator";

/** A conversation on text `canonical_id`, read-only or not. */
const conv = (canonical_id: number, read_only: boolean): ConversationView => ({
  id: 1,
  canonical_id,
  read_only,
  turns: [],
});
/** A provider whose key comes from `key_source`. */
const provider = (key_source: ProviderInfo["key_source"]): ProviderInfo => ({
  name: "anthropic",
  default_model: "m",
  needs_key: true,
  has_key: key_source !== null,
  key_source,
  key_env: "ANTHROPIC_API_KEY",
});

describe("interrogator helpers", () => {
  test("conversationCaption", () => {
    expect(conversationCaption(conv(7, false), 7)).toBeNull();
    expect(conversationCaption(conv(7, true), 7)).toBe("earlier conversation");
    expect(conversationCaption(conv(5, true), 7)).toBe("on an earlier version of the text");
  });
  test("earlierLabel", () => {
    const s = { id: 1, canonical_id: 7, turns: 1, created_at: "2026-11-02 10:00:00" };
    const local = new Date(Date.UTC(2026, 10, 2, 10)).toLocaleString(undefined, CREATED_AT_FORMAT);
    expect(earlierLabel(s, 7)).toBe(`${local} · 1 question`);
    expect(earlierLabel({ ...s, turns: 3, canonical_id: 5 }, 7)).toBe(
      `${local} · 3 questions · on an earlier version of the text`,
    );
    // A time that is not SQLite's is shown as it is, never dropped.
    expect(earlierLabel({ ...s, created_at: "yesterday" }, 7)).toBe("yesterday · 1 question");
  });
  /** SQLite's `datetime('now')` text is UTC with no zone; anything else is not taken for a time. */
  test("parseSqliteUtc", () => {
    expect(parseSqliteUtc("2026-11-02 10:00:00")?.toISOString()).toBe("2026-11-02T10:00:00.000Z");
    expect(parseSqliteUtc("2026-12-31 23:59:59")?.toISOString()).toBe("2026-12-31T23:59:59.000Z");
    expect(parseSqliteUtc("yesterday")).toBeNull();
    expect(parseSqliteUtc("2026-11-02T10:00:00Z")).toBeNull();
    expect(parseSqliteUtc("2026-13-02 10:00:00")).toBeNull();
    expect(parseSqliteUtc("")).toBeNull();
  });
  test("turnCaption", () => {
    const t = { model: "ollama:qwen3", mode: "whole_paper" } as TurnView;
    expect(turnCaption(t)).toBe("ollama:qwen3 · whole paper");
    expect(turnCaption({ ...t, mode: "retrieval" })).toBe("ollama:qwen3 · passages");
  });
  test("embedderPrompt names bmlib's model size as the brief does", () => {
    expect(embedderPrompt(1_157_672_160)).toBe(
      "Answering from this paper needs the search model (1.1 GB, downloaded once). Download it?",
    );
    expect(embedderPrompt(null)).toBe(
      "Answering from this paper needs the search model (downloaded once). Download it?",
    );
  });
  test("mobileDataPrompt asks once more, naming the phone's model size", () => {
    expect(mobileDataPrompt(634_554_720)).toBe(
      "This device is on mobile data. Download 0.6 GB now? Keep StudyAnalyzer open until it is done.",
    );
    expect(mobileDataPrompt(null)).toBe(
      "This device is on mobile data. Download now? Keep StudyAnalyzer open until it is done.",
    );
  });
  test("afterDownloadPress asks once more on mobile data and downloads otherwise", () => {
    expect(afterDownloadPress(true)).toBe("ask");
    expect(afterDownloadPress(false)).toBe("download");
  });
  test("keyStatus names where the key comes from", () => {
    expect(keyStatus(provider(null))).toBe("none");
    expect(keyStatus(provider("keychain"))).toBe("saved");
    expect(keyStatus(provider("env"))).toBe("from ANTHROPIC_API_KEY");
  });
  test("modelChoices", () => {
    expect(modelChoices(null, "m")).toBeNull();
    expect(modelChoices([], "m")).toBeNull();
    expect(modelChoices(["a", "b"], "b")).toEqual(["a", "b"]);
    expect(modelChoices(["a", "b"], " c ")).toEqual(["c", "a", "b"]);
    expect(modelChoices(["a", "b"], "")).toEqual(["a", "b"]);
  });

  test("parseContextTokens", () => {
    expect(parseContextTokens("  ")).toEqual({ kind: "clear" });
    expect(parseContextTokens("8192")).toEqual({ kind: "set", tokens: 8192 });
    expect(parseContextTokens("32,768")).toEqual({ kind: "set", tokens: 32768 });
    for (const bad of ["0", "-5", "1.5", "1e4", "abc", "99999999999999999999"]) {
      expect(parseContextTokens(bad)).toEqual({ kind: "invalid" });
    }
  });
});
