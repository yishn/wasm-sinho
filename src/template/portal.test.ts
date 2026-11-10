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

test("Portal renders children into head", () => {
  const el = new components.PortalComponent();
  document.body.append(el);

  const portalChildren = document.head.querySelectorAll("p");
  assert.deepStrictEqual(
    Array.from(portalChildren, (child) => child.textContent),
    ["first portal child", "second portal child"],
  );
  assert.strictEqual(el.shadowRoot!.textContent, "component content");

  el.remove();

  assert.strictEqual(document.head.querySelectorAll("p").length, 0);
});
