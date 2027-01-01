import { expect, test } from "vitest";
import { appHeight } from "./viewport";

test("the keyboard takes its height off the app", () => expect(appHeight({ height: 490.4, scale: 1 })).toBe(490));

test("pinching in does not shrink the app", () => expect(appHeight({ height: 420, scale: 2 })).toBe(840));
