export function snakeCaseToCamelCase(str) {
  return str.replace(/(_[a-z])/g, (group) => group.slice(1).toUpperCase());
}

export function snakeCaseToKebabCase(str) {
  return str.replace(/_/g, "-");
}

export function rustNameToEventName(str) {
  return snakeCaseToKebabCase(str).replace(/^on_/, "");
}

export function defineProperty(el, name, get, set) {
  Object.defineProperty(el, name, {
    get,
    set,
  });
}

export function addEventListener(el, type, listener) {
  el.addEventListener(type, listener);
}

export function removeEventListener(el, type, listener) {
  el.removeEventListener(type, listener);
}
