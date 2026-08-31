const componentSym = Symbol("component");
const components = {};

/**
 * @typedef {import("./prop.js").Prop} Prop
 */
/**
 * @typedef {import("./event.js").EventProp} EventProp
 */

/**
 * @param {string} name
 * @param {string} tagName
 * @param {() => Array<Prop | EventProp>} props
 */
export function defineComponent(name, tagName, props) {
  if (components.hasOwnProperty(name)) {
    throw new Error(`Component "${name}" is already defined.`);
  }

  const observedAttributes = [];
  const attributePropMap = new Map();

  for (const prop of props) {
    if (prop.type === "prop" && prop.attrTransform) {
      if (!prop.unobserved) {
        observedAttributes.push(prop.attrName);
      }

      attributePropMap.set(prop.attrName, prop);
    }
  }

  components[name] = class extends HTMLElement {
    static observedAttributes = observedAttributes;
    [componentSym] = {};

    constructor() {
      super();

      this.attachShadow({ mode: "open" });
    }

    connectedCallback() {
      const handle = this[componentSym].onMount(this, this.shadowRoot);
      this[componentSym].mountHandle = handle;
    }

    disconnectedCallback() {
      this[componentSym].mountHandle?.free();
    }

    attributeChangedCallback(name, _, value) {
      const prop = attributePropMap.get(name);

      if (prop) {
        this[prop.name] = value != null ? prop.attrTransform(value) : undefined;
      }
    }
  };

  customElements.define(tagName, components[name]);

  return components[name];
}

/**
 *
 * @param {string} name
 * @param {(el: HTMLElement) => { free: () => void }} onSetup
 * @param {(el: HTMLElement, shadowRoot: ShadowRoot) => { free: () => void }} onMount
 * @returns {HTMLElement} The created component instance.
 */
export function createComponent(name, onSetup, onMount) {
  if (!components.hasOwnProperty(name)) {
    throw new Error(`Component "${name}" is not defined.`);
  }

  const component = new components[name]();
  component[componentSym].setupHandle = onSetup(component);
  component[componentSym].onMount = onMount;
  return component;
}
