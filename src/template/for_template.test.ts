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

test("For", async () => {
  const el = new components.StringUl();
  document.body.append(el);

  const children = () => el.shadowRoot!.querySelector("ul")!.children;
  assert.strictEqual(children().length, 0);

  el.list = ["a", "b", "c"];
  assert.strictEqual(children().length, 3);
  const [a1, b1, c1] = children();

  el.list = ["b", "c", "a"];
  const [b2, c2, a2] = children();
  assert.strictEqual(a1, a2);
  assert.strictEqual(b1, b2);
  assert.strictEqual(c1, c2);

  el.list = ["d", "a", "e", "b"];
  assert.strictEqual(children().length, 4);
  const [d3, a3, e3, b3] = children();
  assert.strictEqual(a2, a3);
  assert.strictEqual(b2, b3);
  assert.notStrictEqual(d3, b2);
  assert.notStrictEqual(e3, a2);

  el.list = ["a", "e", "b"];
  assert.strictEqual(children().length, 3);
  const [a4, e4, b4] = children();
  assert.strictEqual(a3, a4);
  assert.strictEqual(e3, e4);
  assert.strictEqual(b3, b4);

  el.list = [];
  assert.strictEqual(children().length, 0);
});

test("Fragment and If in For", async () => {
  const el = new components.NestedIfUl();
  document.body.append(el);

  const children = () => el.shadowRoot!.querySelector("ul")!.children;
  assert.strictEqual(children().length, 0);

  el.list = ["a", "b", "c"];
  assert.strictEqual(children().length, 1);
  assert.strictEqual(children()[0].textContent, "b");

  el.list = ["a", "c"];
  assert.strictEqual(children().length, 0);

  el.list = ["b", "b", "b"];
  assert.strictEqual(children().length, 3);

  el.list = ["b", "b", "b", "d"];
  assert.strictEqual(children().length, 4);
  assert.strictEqual(children()[3].textContent, "special");
});

test("keyed conditional disposes the old branch before updating bindings", async () => {
  const el = new components.KeyedConditional();
  el.value = "red";
  document.body.append(el);

  assert.strictEqual(el.shadowRoot!.querySelector("div")?.className, "red");
  el.value = null;
  assert.strictEqual(el.shadowRoot!.querySelector("div"), null);
  assert.strictEqual(el.shadowRoot!.querySelector("span")?.className, "empty");
  el.value = "blue";
  assert.strictEqual(el.shadowRoot!.querySelector("span"), null);
  assert.strictEqual(el.shadowRoot!.querySelector("div")?.className, "blue");
});

test("keyed items retain identity and correct indices and values", async () => {
  const el = new components.IndexedStringUl();
  document.body.append(el);
  const items = () => [...el.shadowRoot!.querySelectorAll("li")];

  el.list = ["a:one", "b:two", "c:three"];
  const [a, b, c] = items();
  el.list = ["c:THREE", "a:ONE", "b:TWO"];
  assert.deepStrictEqual(items(), [c, a, b]);
  assert.deepStrictEqual(items().map((item) => item.textContent), [
    "0:c:THREE", "1:a:ONE", "2:b:TWO",
  ]);

  el.list = ["c:new", "a:new", "b:new"];
  assert.deepStrictEqual(items(), [c, a, b]);
  assert.deepStrictEqual(items().map((item) => item.textContent), [
    "0:c:new", "1:a:new", "2:b:new",
  ]);

  el.list = ["b:last"];
  assert.deepStrictEqual(items(), [b]);
  assert.strictEqual(b.textContent, "0:b:last");
});
