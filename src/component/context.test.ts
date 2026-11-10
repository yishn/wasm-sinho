import assert from "node:assert";
import { afterEach, beforeEach, test } from "node:test";
import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { type components, setup } from "../../test-components/lib.ts";

let contextProvider: components.ContextProvider;

beforeEach(async () => {
  GlobalRegistrator.register();

  const components = await setup();
  contextProvider = new components.ContextProvider();

  document.body.append(contextProvider);
});

afterEach(async () => {
  await GlobalRegistrator.unregister();
});

const contextConsumer1 = () =>
  contextProvider
    .shadowRoot!.querySelector<components.MiddleComponent>(
      "test-middle-component",
    )!
    .shadowRoot!.querySelector<components.ContextConsumer>(
      "test-context-consumer",
    )!;

const contextConsumer2 = () =>
  contextProvider.shadowRoot!.querySelector<components.ContextConsumer>(
    "test-context-consumer",
  )!;

test("Context should be propagated deeply", () => {
  assert.strictEqual(contextConsumer1().shadowRoot!.textContent, "Hello");
  assert.strictEqual(contextConsumer2().shadowRoot!.textContent, "Hello");

  contextProvider.greeting = "Goodbye";

  assert.strictEqual(contextConsumer1().shadowRoot!.textContent, "Goodbye");
  assert.strictEqual(contextConsumer2().shadowRoot!.textContent, "Goodbye");
});

test("Context can be overridden locally", () => {
  contextConsumer1().greeting = "Hi";

  assert.strictEqual(contextConsumer1().shadowRoot!.textContent, "Hi");
  assert.strictEqual(contextConsumer2().shadowRoot!.textContent, "Hello");

  contextProvider.greeting = "Farewell";

  assert.strictEqual(contextConsumer1().shadowRoot!.textContent, "Hi");
  assert.strictEqual(contextConsumer2().shadowRoot!.textContent, "Farewell");

  contextConsumer1().greeting = undefined;

  assert.strictEqual(contextConsumer1().shadowRoot!.textContent, "Farewell");
  assert.strictEqual(contextConsumer2().shadowRoot!.textContent, "Farewell");
});
