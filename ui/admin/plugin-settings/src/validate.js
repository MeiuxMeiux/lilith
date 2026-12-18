// Inline validation for the schema subset (src/schema.js). Messages are plain sentences
// shown under the control; the server re-validates every save against the same schema.

const FORMAT = {
  email: [/^[^\s@]+@[^\s@]+\.[^\s@]+$/, 'Enter an email address like name@example.com.'],
  date: [/^\d{4}-\d{2}-\d{2}$/, 'Enter a date as YYYY-MM-DD.'],
  time: [/^\d{2}:\d{2}(:\d{2})?$/, 'Enter a time as HH:MM.'],
  color: [/^#[0-9a-f]{6}$/i, 'Enter a six-digit hex color.'],
};

const empty = (v) => v === undefined || v === null || v === '' || (Array.isArray(v) && v.length === 0);

function uri(v) {
  try {
    return ['http:', 'https:'].includes(new URL(v).protocol);
  } catch {
    return false;
  }
}

function text(f, v) {
  if (typeof v !== 'string') return 'Enter text.';
  if (f.minLength !== undefined && v.length < f.minLength) return `Use at least ${f.minLength} characters.`;
  if (f.maxLength !== undefined && v.length > f.maxLength) return `Use at most ${f.maxLength} characters.`;
  if (f.pattern) {
    let re = null;
    try {
      re = new RegExp(f.pattern, 'u');
    } catch {
      re = null;
    }
    if (re && !re.test(v)) return 'This value is not in the expected form.';
  }
  if (f.format === 'uri' && !uri(v)) return 'Enter a full web address that starts with https.';
  const fm = FORMAT[f.format];
  if (fm && !fm[0].test(v)) return fm[1];
  return '';
}

function number(f, v) {
  if (typeof v !== 'number' || !Number.isFinite(v)) return 'Enter a number.';
  if (f.kind === 'integer' && !Number.isInteger(v)) return 'Enter a whole number.';
  if (f.min !== undefined && v < f.min) return `Use ${f.min} or more.`;
  if (f.max !== undefined && v > f.max) return `Use ${f.max} or less.`;
  return '';
}

/** Error message for one field's value ('' when valid). Secrets never validate here. */
export function validate(f, v) {
  if (f.kind === 'secret' || f.kind === 'unsupported' || f.kind === 'object') return '';
  if (empty(v)) return f.required && f.kind !== 'boolean' ? 'This setting is required.' : '';
  if (f.kind === 'string') return text(f, v);
  if (f.kind === 'number' || f.kind === 'integer') return number(f, v);
  if (f.kind === 'boolean') return typeof v === 'boolean' ? '' : 'Choose on or off.';
  if (f.kind === 'enum') return f.options.includes(v) ? '' : 'Choose one of the listed options.';
  if (!Array.isArray(v) || !v.every((x) => f.options.includes(x))) return 'Choose only listed options.';
  return new Set(v).size === v.length ? '' : 'Each option can be chosen once.';
}

/** Every error keyed by dotted path; empty object when the whole form is valid. */
export function validateAll(fs, values) {
  const out = {};
  for (const f of fs) {
    const v = values?.[f.key];
    if (f.kind === 'object') Object.assign(out, validateAll(f.children, v && typeof v === 'object' ? v : {}));
    else {
      const e = validate(f, v);
      if (e) out[f.path] = e;
    }
  }
  return out;
}

/** Turn a control's raw text into the field's value type (numbers stay NaN when bad). */
export function coerce(f, raw) {
  if (f.kind !== 'number' && f.kind !== 'integer') return raw;
  const s = String(raw ?? '').trim();
  return s === '' ? undefined : Number(s);
}
