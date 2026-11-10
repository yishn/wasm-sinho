const styleSheetRegistrySym = Symbol("styleSheetRegistry");
const globalStyleSheetRegistry = new Map();

export const head = () => window.document.head;

export const document = () => window.document;

const getLocalStyleSheetRegistry = (obj) =>
  (obj[styleSheetRegistrySym] ??= new Map());

export function useStyleSheet(styleRoot, css) {
  if (!globalStyleSheetRegistry.has(css)) {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    globalStyleSheetRegistry.set(css, {
      sheet,
      refs: 0,
    });
  }

  const globalEntry = globalStyleSheetRegistry.get(css);
  globalEntry.refs++;

  const registry = getLocalStyleSheetRegistry(styleRoot);

  if (!registry.has(css)) {
    registry.set(css, {
      sheet: globalEntry.sheet,
      refs: 0,
    });
  }

  const entry = registry.get(css);
  entry.refs++;

  styleRoot.adoptedStyleSheets.push(entry.sheet);

  return () => {
    if (!--entry.refs) {
      registry.delete(css);
      styleRoot.adoptedStyleSheets = styleRoot.adoptedStyleSheets.filter(
        (sheet) => sheet !== entry.sheet,
      );
    }

    if (!--globalEntry.refs) {
      globalStyleSheetRegistry.delete(css);
    }
  };
}
