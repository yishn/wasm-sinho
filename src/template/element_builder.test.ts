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

test("SVG elements use the correct namespaces", () => {
  const el = new components.SvgNamespaceComponent();
  document.body.append(el);

  const [svg] = el.shadowRoot!.children;
  const [circle, foreignObject] = svg.children;
  const [div] = foreignObject.children;
  const [nestedSvg] = div.children;
  const [nestedCircle] = nestedSvg.children;

  assert.strictEqual(svg.namespaceURI, "http://www.w3.org/2000/svg");
  assert.strictEqual(circle.namespaceURI, "http://www.w3.org/2000/svg");
  assert.strictEqual(
    foreignObject.namespaceURI,
    "http://www.w3.org/2000/svg",
  );
  assert.strictEqual(div.namespaceURI, "http://www.w3.org/1999/xhtml");
  assert.strictEqual(nestedSvg.namespaceURI, "http://www.w3.org/2000/svg");
  assert.strictEqual(nestedCircle.namespaceURI, "http://www.w3.org/2000/svg");
});
