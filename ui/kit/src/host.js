// Shared custom-element extension for every li-* component.
// Styles go in through constructable stylesheets (adoptedStyleSheets): no <style>
// element and no style attribute is ever written, so a strict CSP (no 'unsafe-inline')
// holds. Form controls get ElementInternals so they submit with a parent <form>.
const sheets = new Map();

function sheet(css) {
  if (!sheets.has(css)) {
    let s = null;
    try {
      s = new CSSStyleSheet();
      s.replaceSync(css);
    } catch {
      s = null; // no constructable sheets: unstyled but working, never inline CSS
    }
    sheets.set(css, s);
  }
  return sheets.get(css);
}

/** Build the `extend` hook for `<svelte:options customElement>`. */
export function kit(css, { form = false } = {}) {
  return (Base) =>
    class extends Base {
      static formAssociated = form;
      constructor() {
        super();
        if (form) this.internals = this.attachInternals?.() ?? null;
        const root = this.shadowRoot;
        const s = sheet(css);
        if (root && s && 'adoptedStyleSheets' in root) root.adoptedStyleSheets = [s];
      }
      /** Focus the inner control, not the host. */
      focus(opts) {
        const el = this.shadowRoot?.querySelector('[data-focus]');
        if (el) el.focus(opts);
        else super.focus(opts);
      }
    };
}

/** Fire a bubbling, composed event from the host. */
export function emit(el, type, detail) {
  el.dispatchEvent(new CustomEvent(type, { bubbles: true, composed: true, detail }));
}

/** Set a form-associated element's submitted value (null = not submitted). */
export function formValue(el, value) {
  el.internals?.setFormValue?.(value);
}

/** The form this element belongs to. */
export function formOf(el) {
  return el.internals?.form ?? el.closest('form');
}
