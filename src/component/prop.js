export const stringAttrTransform = (x) => x;
export const numberAttrTransform = (x) => +x;
export const booleanAttrTransform = () => true;
export const jsonAttrTransform = (x) => JSON.parse(x);

export function createProp(
  name,
  attrName,
  attrTransform,
  unobserved,
  get,
  set,
) {
  return {
    type: "prop",
    name,
    attrName,
    attrTransform,
    unobserved,
    get,
    set,
  };
}
