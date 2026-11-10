import assert from "node:assert";
import { afterEach, beforeEach, test } from "node:test";
import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { setup } from "../../test-components/lib.ts";

let components: Awaited<ReturnType<typeof setup>>;

beforeEach(async () => {
  GlobalRegistrator.register();

  components = await setup();
});

afterEach(async () => {
  document.body.replaceChildren();
  await GlobalRegistrator.unregister();
});

test("Dynamic styles", () => {
  const el = new components.DynamicStyleComponent();
  document.body.append(el);

  const style = el.shadowRoot!.querySelector("style")!;
  assert.strictEqual(style.textContent, "p { color: red; }");

  el.css = "p { color: blue; }";
  assert.strictEqual(style.textContent, "p { color: blue; }");
});

test("Dynamic light styles", () => {
  const el = new components.DynamicLightStyleComponent();
  document.body.append(el);

  const style = document.head.querySelector("style")!;
  assert.strictEqual(style.textContent, "p { color: red; }");

  el.css = "p { color: blue; }";
  assert.strictEqual(style.textContent, "p { color: blue; }");
});

test("Static styles", () => {
  const el = new components.StaticStyleComponent();
  document.body.append(el);

  const sheets = el.shadowRoot!.adoptedStyleSheets;
  assert.strictEqual(sheets.length, 1);
  assert.match(sheets[0].cssRules[0].cssText, /color:\s*red/);

  el.remove();
  assert.strictEqual(el.shadowRoot!.adoptedStyleSheets.length, 0);
});

test("Static light styles", () => {
  const el = new components.StaticLightStyleComponent();
  document.body.append(el);

  const sheets = document.adoptedStyleSheets;
  assert.strictEqual(sheets.length, 1);
  assert.match(sheets[0].cssRules[0].cssText, /color:\s*red/);

  el.remove();
  assert.strictEqual(document.adoptedStyleSheets.length, 0);
});
