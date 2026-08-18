export const STRING_ATTR_TRANSFORM = (x) => x;
export const NUMBER_ATTR_TRANSFORM = (x) => +x;
export const BOOLEAN_ATTR_TRANSFORM = () => true;
export const JSON_ATTR_TRANSFORM = (x) => JSON.parse(x);
