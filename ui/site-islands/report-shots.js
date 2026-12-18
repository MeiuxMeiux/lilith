// Report shots: client hints only (the server re-checks), opt-in capture, blob: thumbs.
export const TYPES = ['image/png', 'image/jpeg', 'image/webp'];
export const MAX = 3;
export const BYTES = 4 * 1024 * 1024;

/** Why `file` cannot join `have` shots, as a server-style code; null when it can. */
export function hint(have, file) {
  if (have >= MAX) return 'too_many_shots';
  if (!TYPES.includes(file.type)) return 'bad_image';
  if (file.size > BYTES) return 'too_large';
  return null;
}

/** One PNG frame of a picked surface; click handlers only. Every track stops after. */
export async function capture(md = navigator.mediaDevices) {
  const s = await md.getDisplayMedia({ video: true, audio: false, preferCurrentTab: true });
  try {
    const [t] = s.getVideoTracks();
    let src;
    if (globalThis.ImageCapture) src = await new ImageCapture(t).grabFrame();
    else {
      src = document.createElement('video');
      src.muted = true;
      src.srcObject = s;
      await src.play();
    }
    const c = document.createElement('canvas');
    c.width = src.width || src.videoWidth;
    c.height = src.height || src.videoHeight;
    c.getContext('2d').drawImage(src, 0, 0);
    const blob = await new Promise((r) => c.toBlob(r, 'image/png'));
    if (!blob) throw new Error('no frame');
    return new File([blob], 'capture.png', { type: 'image/png' });
  } finally {
    s.getTracks().forEach((t) => t.stop());
  }
}

/** Re-draw the thumbnail list; each has a Remove button calling `drop(i)`. */
export function thumbs(ul, shots, drop) {
  for (const li of ul.children) URL.revokeObjectURL(li.firstChild.src);
  ul.replaceChildren(
    ...shots.map((f, i) => {
      const li = document.createElement('li');
      const img = document.createElement('img');
      img.src = URL.createObjectURL(f);
      img.alt = `Screenshot ${i + 1}`;
      img.width = 96;
      const x = document.createElement('button');
      x.type = 'button';
      x.textContent = 'Remove';
      x.setAttribute('aria-label', `Remove screenshot ${i + 1}`);
      x.addEventListener('click', () => drop(i));
      li.append(img, x);
      return li;
    }),
  );
}
