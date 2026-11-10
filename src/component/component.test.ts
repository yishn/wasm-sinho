import assert from "node:assert";
import { afterEach, beforeEach, test } from "node:test";
import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { setup, type RustEvent } from "../../test-components/lib.ts";

let components: Awaited<ReturnType<typeof setup>>;

beforeEach(async () => {
  GlobalRegistrator.register();

  components = await setup();
});

afterEach(() => {
  GlobalRegistrator.unregister();
});

test("Component with reactive prop", () => {
  const el = new components.Greeting();
  document.body.append(el);

  const renderRoot = el.shadowRoot!;
  const h1 = renderRoot.querySelector("h1")!;

  assert.strictEqual(h1.textContent, "Hello, World!");

  (el as any).name = "John";
  assert.strictEqual(h1.textContent, "Hello, John!");

  (el as any).name = undefined;
  assert.strictEqual(h1.textContent, "Hello, World!");
});

test("Component with attributes", () => {
  const el = new components.GreetingWithAge();
  document.body.append(el);

  const renderRoot = el.shadowRoot!;
  const h1 = renderRoot.querySelector("h1")!;
  const h2 = () => renderRoot.querySelector("h2");

  assert.strictEqual(h1.textContent, "Hello, World!");
  assert.strictEqual(h2(), null);

  el.setAttribute("name", "John");
  assert.strictEqual(h1.textContent, "Hello, John!");
  assert.strictEqual(h2(), null);

  el.setAttribute("age", "25");
  assert.strictEqual(h2()?.textContent, "You are 25 years old");

  el.removeAttribute("name");
  assert.strictEqual(h1.textContent, "Hello, World!");

  el.removeAttribute("age");
  assert.strictEqual(h2(), null);
});

test("Component with events", () => {
  const el = new components.CustomButton();
  document.body.append(el);

  (el as any).text = "Click me";
  let clicked: boolean = false;

  el.addEventListener("button-click", (_evt) => {
    const evt = _evt as RustEvent<MouseEvent>;

    assert(evt.detail instanceof MouseEvent);
    clicked = true;
  });

  el.shadowRoot!.querySelector("button")!.click();
  assert.strictEqual(clicked, true);
});
