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

/**
 * @typedef {Object} EventProp
 * @property {"event"} type
 * @property {string} name
 * @property {Function} setDispatch
 */

/**
 * @param {string} name
 * @param {Function} setDispatch
 * @returns {EventProp}
 */
export function createEvent(name, setDispatch) {
  return { type: "event", name, setDispatch };
}
