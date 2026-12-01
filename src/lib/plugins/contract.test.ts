import { expect, test } from "vitest";
import {
  fenceRenderer,
  frameMessage,
  frameUrl,
  hostMessage,
  hostOrigin,
  MAX_HEIGHT,
  MAX_SOURCE,
} from "./contract";

test("a fence renders in a plugin only by its exact first info word", () => {
  for (const info of ["mermaid", "Mermaid", "  mermaid title=x"])
    expect(fenceRenderer(info)?.id, info).toBe("mermaid");
  for (const info of ["", "js", "mermaidjs", "mer maid", "../mermaid"])
    expect(fenceRenderer(info), info).toBeUndefined();
});

// Catches a frame document moving to an origin `main`'s policy does not frame, or to an app origin.
test("plugin frames come only from the plugin origin's sandbox folder", () => {
  const plugin = fenceRenderer("mermaid");
  expect(plugin && frameUrl(plugin)).toBe("http://docdock-plugin.localhost/sandbox/mermaid.html");
});

// Catches a frame posting its sizes to, or taking a fence from, anything but the UI's origin.
test("a frame's host is only the plain origin its document names", () => {
  expect(hostOrigin("http://tauri.localhost")).toBe("http://tauri.localhost");
  expect(hostOrigin("http://localhost:1420")).toBe("http://localhost:1420");
  for (const named of [
    null,
    undefined,
    "",
    "null",
    "*",
    "/",
    "http://tauri.localhost/",
    "http://tauri.localhost/x",
    "javascript:alert(1)",
    "data:text/html,x",
  ])
    expect(hostOrigin(named), String(named)).toBeNull();
});

test("a frame accepts only a render message, rebuilt from its known fields", () => {
  expect(hostMessage({ v: 0, type: "render", source: "graph TD", extra: 1 })).toEqual({
    v: 0,
    type: "render",
    source: "graph TD",
  });
  for (const data of [
    null,
    "graph TD",
    [0, "render", "graph TD"],
    { v: 1, type: "render", source: "graph TD" },
    { v: 0, type: "size", source: "graph TD" },
    { v: 0, type: "render", source: 1 },
    { v: 0, type: "render", source: "x".repeat(MAX_SOURCE + 1) },
  ])
    expect(hostMessage(data), JSON.stringify(data)?.slice(0, 40)).toBeNull();
});

// Catches a frame growing the note without bound, breaking its layout with a bad height or showing
// a tall diagram clipped instead of its code.
test("the host accepts only bounded sizes and errors from a frame", () => {
  expect(frameMessage({ v: 0, type: "size", height: 120.2, extra: 1 })).toEqual({
    v: 0,
    type: "size",
    height: 121,
  });
  expect(frameMessage({ v: 0, type: "size", height: MAX_HEIGHT })).toMatchObject({
    height: MAX_HEIGHT,
  });
  expect(frameMessage({ v: 0, type: "size", height: MAX_HEIGHT + 0.5 })).toEqual({
    v: 0,
    type: "error",
  });
  expect(frameMessage({ v: 0, type: "error", detail: "x" })).toEqual({ v: 0, type: "error" });
  for (const data of [
    null,
    1234,
    { v: 1, type: "size", height: 10 },
    { v: 0, type: "render", source: "x" },
    { v: 0, type: "size", height: "10" },
    { v: 0, type: "size", height: -1 },
    { v: 0, type: "size", height: Number.NaN },
    { v: 0, type: "size", height: Number.POSITIVE_INFINITY },
  ])
    expect(frameMessage(data), String(data && JSON.stringify(data))).toBeNull();
});
