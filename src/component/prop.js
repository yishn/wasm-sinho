export const stringAttrTransform = (x) => x;
export const numberAttrTransform = (x) => +x;
export const booleanAttrTransform = () => true;
export const jsonAttrTransform = (x) => JSON.parse(x);

export function snakeCaseToCamelCase(str) {
  return str.replace(/(_[a-z])/g, (group) => group.slice(1).toUpperCase());
}

export function camelCaseToKebabCase(str) {
  return str.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase();
}
