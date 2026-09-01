export function createCustomEvent(name, detail, bubbles, cancelable, composed) {
  return new CustomEvent(name, {
    detail,
    bubbles,
    cancelable,
    composed,
  });
}

export class RustEvent extends CustomEvent {
  constructor(type, detail, bubbles, cancelable, composed) {
    super(type, {
      detail,
      bubbles,
      cancelable,
      composed,
    });
  }

  borrowDetail(f) {
    f(this.detail);
  }
}

export const _RustEvent = RustEvent;

/**
 * @typedef {Object} EventProp
 * @property {"event"} type
 * @property {string} name
 */

/**
 * @param {string} name
 * @returns {EventProp}
 */
export function createEvent(name) {
  return { type: "event", name };
}

export function dispatchEvent(node, evt) {
  return node.dispatchEvent(evt);
}
