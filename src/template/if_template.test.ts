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
  await GlobalRegistrator.unregister();
});

test("If", async () => {
  const el = new components.ExtendedMessageStrip();
  el.success = true;
  document.body.append(el);

  const h1 = () => el.shadowRoot!.querySelector("h1");
  assert.strictEqual(h1()?.textContent, "Success!");

  el.success = false;
  assert.strictEqual(h1()?.textContent, "Failure");
  const innerElement = el.childNodes[1];

  el.failMessage = "Unknown Failure";
  assert.strictEqual(h1()?.textContent, "Unknown Failure");
  assert.strictEqual(el.childNodes[1], innerElement);

  el.obj = "Object Success!";
  assert.strictEqual(h1()?.textContent, "Object Success!");

  el.obj = undefined;
  assert.strictEqual(h1()?.textContent, "Unknown Failure");

  el.success = true;
  assert.strictEqual(h1()?.textContent, "Success!");
});
