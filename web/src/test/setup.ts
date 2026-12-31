// jsdom has no layout engine, so `getClientRects()` returns an empty list for
// every element and tabbable (used by focus-trap) treats them all as hidden.
// Give elements one synthetic rect so focus traps exercise real focus flow in
// unit tests (modal focus, Tab wraps, restore focus).
if (typeof HTMLElement !== "undefined") {
  HTMLElement.prototype.getClientRects = function getClientRects() {
    return Object.assign([{}], { item: () => ({}) }) as unknown as DOMRectList;
  };
}
