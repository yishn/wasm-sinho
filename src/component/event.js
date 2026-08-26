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

export function createEvent(name, setDispatch) {
  return { type: "event", name, setDispatch };
}
