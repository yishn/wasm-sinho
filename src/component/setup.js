export function snakeCaseToCamelCase(str) {
  return str.replace(/(_[a-z])/g, (group) => group.slice(1).toUpperCase());
}

export function snakeCaseToKebabCase(str) {
  return str.replace(/_/g, "-");
}
