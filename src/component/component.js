const sym = Symbol("component");
const allComponents = {};

export const exportedComponents = {};

export function camelCaseToKebabCase(str) {
  return str.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase();
}

/**
 * @typedef {import("./prop.js").Prop} Prop
 */
/**
 * @typedef {import("./event.js").EventProp} EventProp
 */

export const into = (x) => x;
export const withValue = (value, f) => f(value);

export function getComponentClass(
  id,
  tagName,
  props,
  shadowRoot,
  onSetup,
  onMount,
) {
  if (allComponents.hasOwnProperty(id)) {
    return allComponents[id];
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

  allComponents[id] = class extends HTMLElement {
    static observedAttributes = observedAttributes;
    static [sym] = { tagName };

    [sym] = {};

    constructor(f) {
      super();

      this[sym].renderRoot = shadowRoot
        ? this.attachShadow({ mode: "open" })
        : this;
      this[sym].props = onSetup(this, f);
    }

    connectedCallback() {
      this[sym].mountHandle = onMount(
        this[sym].props,
        this,
        this[sym].renderRoot,
      );
    }

    disconnectedCallback() {
      this[sym].mountHandle?.free();
    }

    attributeChangedCallback(name, _, value) {
      const prop = attributePropMap.get(name);

      if (prop) {
        this[prop.name] = value != null ? prop.attrTransform(value) : undefined;
      }
    }
  };

  return allComponents[id];
}

export function exportComponent(name, id) {
  if (exportedComponents.hasOwnProperty(name)) {
    throw new Error(`Component ${name} is already exported.`);
  } else if (!allComponents.hasOwnProperty(id)) {
    throw new Error(`Component ${id} is not defined.`);
  }

  exportedComponents[name] = allComponents[id];
}

export function createComponent(id, f) {
  if (!allComponents.hasOwnProperty(id)) {
    throw new Error(`Component ${id} is not defined.`);
  }

  return new allComponents[id](f);
}

export function defineComponents(prefix, ...components) {
  if (components.length == 0) {
    components = Object.values(allComponents);
  }

  for (const component of components) {
    if (component.constructor == HTMLElement.constructor && sym in component) {
      const tagName = prefix + component[sym].tagName;

      customElements.define(
        tagName.includes("-") ? tagName : "x-" + tagName,
        component,
      );
    } else {
      throw new Error(`Component is not a custom element created by sinho.`);
    }
  }
}
