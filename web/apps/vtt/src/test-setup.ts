// Shared setup for component tests (vitest.config.ts → setupFiles).

// jsdom has no modal dialogs.
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.open = true;
};
// Like browsers, closing fires "close" (Modal unmounts on it).
HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
  if (!this.open) return;
  this.open = false;
  this.dispatchEvent(new Event("close"));
};

// jsdom hides popovers but can't open them, and what's hidden can't take the focus.
HTMLElement.prototype.showPopover ??= function (this: HTMLElement) {
  this.style.display = "block";
};
// Nor does it know the selector for an open one.
const matches = Element.prototype.matches;
Element.prototype.matches = function (this: Element, selector: string): boolean {
  if (selector === ":popover-open") return (this as HTMLElement).style.display === "block";
  return matches.call(this, selector);
} as typeof matches;

// jsdom has no layout, so nothing ever resizes (slidingIndicator.ts watches for it).
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
