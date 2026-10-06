export function createElement(tagName, svg) {
  return !svg
    ? document.createElement(tagName)
    : document.createElementNS("http://www.w3.org/2000/svg", tagName);
}

export function createAnchor() {
  return document.createComment("");
}

export function addEventListener(node, name, listener) {
  node.addEventListener(name, listener);
}

export function removeEventListener(node, name, listener) {
  node.removeEventListener(name, listener);
}

/*
 * The following functions are lifted from Preact <https://preactjs.com/> and
 * modified.
 *
 * The MIT License (MIT)
 *
 * Copyright (c) 2015-present Jason Miller
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in all
 * copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
 * SOFTWARE.
 */

const IS_NON_DIMENSIONAL =
  /^(-|f[lo].*[^se]$|g.{5,}[^ps]$|z|o[pr]|(W.{5})?[lL]i.*(t|mp)$|an|(bo|s).{4}Im|sca|m.{6}[ds]|ta|c.*[st]$|wido|ini)/;

export function setStyle(node, key, value) {
  if (key[0] == "-") {
    node.style.setProperty(key, `${value}`);
  } else {
    node.style[key] =
      value == null
        ? ""
        : typeof value != "number" || IS_NON_DIMENSIONAL.test(key)
          ? `${value}`
          : `${value}px`;
  }
}

export function setProp(node, name, value, heuristic) {
  const removeAttribute =
    value == null || (value === false && !name.includes("-"));

  if (name.startsWith("prop:")) {
    node[name.slice(5)] = value;
  } else if (name.startsWith("attr:")) {
    name = name.slice(5);
    if (!removeAttribute) {
      node.setAttribute(name, value);
    } else {
      node.removeAttribute(name);
    }
  } else if (!["innerHTML", "outerHTML"].includes(name)) {
    if (
      ![
        // Default value in browsers is `-1` and an empty string is
        // cast to `0` instead
        "tabIndex",
        "role",
        ...(heuristic
          ? [
              "width",
              "height",
              "href",
              "list",
              "form",
              "download",
              "rowSpan",
              "colSpan",
            ]
          : []),
      ].includes(name) &&
      name in node
    ) {
      try {
        node[name] = value;
        return;
      } catch (e) {}
    }

    // aria- and data- attributes have no boolean representation.
    // A `false` value is different from the attribute not being
    // present, so we can't remove it. For non-boolean aria
    // attributes we could treat false as a removal, but the
    // amount of exceptions would cost too many bytes. On top of
    // that other frameworks generally stringify `false`.

    if (typeof value == "function") {
      // never serialize functions as attribute values
    } else if (!removeAttribute) {
      node.setAttribute(name, value);
    } else {
      node.removeAttribute(name);
    }
  }
}
