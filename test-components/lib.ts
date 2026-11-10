import { readFile } from "node:fs/promises";

export type * from "./pkg/test_components.js";

const wasm = await readFile(
  new URL("./pkg/test_components_bg.wasm", import.meta.url),
);

export async function setup() {
  const mod = await import("./pkg/test_components.js");

  mod.initSync({ module: wasm });
  mod.defineComponents("test-");

  return mod.components;
}
