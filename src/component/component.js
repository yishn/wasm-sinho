const components = {};

/**
 * @typedef {import("./prop.js").Prop} Prop
 */
/**
 * @typedef {import("./event.js").EventProp} EventProp
 */

/**
 * @param {string} name
 * @param {() => Array<Prop | EventProp>} props
 * @param {(el: HTMLElement) => { free: () => void }} onSetup
 * @param {(el: HTMLElement, shadowRoot: ShadowRoot) => { free: () => void }} onMount
 */
export function createComponent(name, tagName, props, onSetup, onMount) {
  if (!components.hasOwnProperty(name)) {
    const observedAttributes = [];
    const attributePropMap = new Map();

    for (const prop of props()) {
      if (prop.type === "prop" && prop.attrTransform) {
        if (!prop.unobserved) {
          observedAttributes.push(prop.attrName);
        }

        attributePropMap.set(prop.attrName, prop);
      }
    }

    let componentSym = Symbol("component");

    components[name] = class extends HTMLElement {
      static observedAttributes = observedAttributes;
      [componentSym] = {};

      constructor() {
        super();

        this.attachShadow({ mode: "open" });

        const handle = onSetup(this);
        this[componentSym].setupHandle = handle;
      }

      connectedCallback() {
        const handle = onMount(this, this.shadowRoot);
        this[componentSym].mountHandle = handle;
      }

      disconnectedCallback() {
        this[componentSym].mountHandle?.free();
      }

      attributeChangedCallback(name, _, value) {
        const prop = attributePropMap.get(name);

        if (prop) {
          this[prop.name] =
            value != null ? prop.attrTransform(value) : undefined;
        }
      }
    };

    customElements.define(tagName, components[name]);
  }

  return new components[name]();
}
