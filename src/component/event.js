export class RustEvent extends Event {
  constructor(type, detail, bubbles, cancelable, composed) {
    super(type, {
      bubbles,
      cancelable,
      composed,
    });

    this._detail = detail;
  }

  _borrowDetail(f) {
    return f(this._detail);
  }

  get detail() {
    return this._detail.getDetail();
  }

  set detail(value) {
    this._detail.setDetail(value);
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
export function createEventProp(name) {
  return { type: "event", name };
}

export function dispatchEvent(node, evt) {
  return node.dispatchEvent(evt);
}
