export declare class RustEvent<T> extends Event {
  private constructor(type: string);

  detail: T;
}

export function defineComponents(
  prefix: string,
  ...components: HTMLElement[]
): void;
