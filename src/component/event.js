export function createCustomEvent(name, detail, bubbles, cancelable, composed) {
  return new CustomEvent(name, {
    detail,
    bubbles,
    cancelable,
    composed,
  });
}
