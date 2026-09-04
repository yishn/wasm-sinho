const componentSym = Symbol("component");
const components = {};

export const exportedComponents = {};

/**
 * @typedef {import("./prop.js").Prop} Prop
 */
/**
 * @typedef {import("./event.js").EventProp} EventProp
 */

export const into = (x) => x;
export const withValue = (value, f) => f(value);

export function getComponentClass(id, props, onSetup, onMount) {
  if (components.hasOwnProperty(id)) {
    return components[id];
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

  components[id] = class extends HTMLElement {
    static observedAttributes = observedAttributes;
    [componentSym] = {};

    constructor(f) {
      super();

      this[componentSym].shadowRoot = this.attachShadow({ mode: "open" });
      this[componentSym].props = onSetup(this, f);
    }

    connectedCallback() {
      this[componentSym].mountHandle = onMount(
        this[componentSym].props,
        this,
        this[componentSym].shadowRoot,
      );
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

  return components[id];
}

export function exportComponent(name, id) {
  if (exportedComponents.hasOwnProperty(name)) {
    throw new Error(`Component ${name} is already exported.`);
  } else if (!components.hasOwnProperty(id)) {
    throw new Error(`Component ${id} is not defined.`);
  }

  exportedComponents[name] = components[id];
}

export function createComponent(id, f) {
  if (!components.hasOwnProperty(id)) {
    throw new Error(`Component ${id} is not defined.`);
  }

  return new components[id](f);
}
