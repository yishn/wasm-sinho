export const STRING_ATTR_TRANSFORM = (x) => x;
export const NUMBER_ATTR_TRANSFORM = (x) => +x;
export const BOOLEAN_ATTR_TRANSFORM = () => true;
export const JSON_ATTR_TRANSFORM = (x) => JSON.parse(x);

export function snakeCaseToCamelCase(str) {
  return str.replace(/(_[a-z])/g, (group) => group.slice(1).toUpperCase());
}

export function camelCaseToKebabCase(str) {
  return str.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase();
}
