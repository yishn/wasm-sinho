export function createTextNode() {
  return document.createTextNode("");
}

export function setTextContent(node, text) {
  if (node.textContent != text) {
    node.textContent = text;
  }
}
