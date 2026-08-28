export const stringAttrTransform = (x) => x;
export const numberAttrTransform = (x) => +x;
export const booleanAttrTransform = () => true;
export const jsonAttrTransform = (x) => JSON.parse(x);

/**
 * @typedef {Object} Prop
 * @property {"prop"} type
 * @property {string} name
 * @property {string} attrName
 * @property {Function | undefined} attrTransform
 * @property {bool} unobserved
 */

/**
 * @param {string} name
 * @param {string} attrName
 * @param {Function | undefined} attrTransform
 * @param {bool} unobserved
 * @returns {Prop}
 */
export function createProp(name, attrName, attrTransform, unobserved) {
  return {
    type: "prop",
    name,
    attrName,
    attrTransform,
    unobserved,
  };
}
