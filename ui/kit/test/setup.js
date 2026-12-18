// Test-only shim: happy-dom lacks ElementInternals. Records what components report so
// tests can assert form values and validity. Never shipped (not imported by src/).
if (!HTMLElement.prototype.attachInternals) {
  HTMLElement.prototype.attachInternals = function () {
    const el = this;
    return {
      value: null,
      validity: { valid: true },
      validationMessage: '',
      get form() { return el.closest('form'); },
      setFormValue(v) { this.value = v; },
      setValidity(flags = {}, msg = '') {
        this.validity = { ...flags, valid: !Object.values(flags).some(Boolean) };
        this.validationMessage = msg;
      },
    };
  };
}
