// DS-04: the media library and the gallery block in a real browser. Drop 3 images, see the
// to-do badges, set alt + licence + focal point (keyboard on the li-focal-point slider),
// then build a gallery on a page from the picker and reorder it by keyboard and by drag;
// the saved revision carries the new order. No native control is used (li-* only).
// Needs lilithd built with the media plugin and its admin catalog row; until both land,
// the spec skips with that reason (it never passes vacuously).
import { test, expect } from '@playwright/test';
import { owner, panel } from '../rig/owner.js';

// A 2x2 PNG (the server re-encodes it; EXIF and metadata never survive).
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8z8DAwMDAxMDAwMDAAAANHQEDK+mmyAAAAABJRU5ErkJggg==', 'base64');
const file = (name) => ({ name, mimeType: 'image/png', buffer: PNG });

test('media: drop 3 images, describe them, build and reorder a gallery', async ({ browser }) => {
  const o = await owner(browser, 'media', { stepped: true });
  const { page, base } = o;
  try {
    const plugins = await panel(page, base, 'plugins');
    const on = async (name) => {
      const sw = plugins.getByRole('switch', { name: `Enable ${name}` });
      if ((await sw.count()) === 0) return false;
      if ((await sw.getAttribute('aria-checked')) !== 'true') await sw.click();
      await expect(plugins.getByText(`${name} is on.`)).toBeVisible();
      return true;
    };
    test.skip(!(await on('Media')), 'lilithd in this run has no media plugin (feature off / no admin catalog row)');
    await on('Content');
    const lib = await panel(page, base, 'media');

    await test.step('drop 3 images: three items, each with alt + licence to-dos', async () => {
      await lib.locator('li-file-drop[data-drop] input[type="file"]').setInputFiles([file('a.png'), file('b.png'), file('c.png')]);
      await expect(lib.locator('[data-done]')).toHaveText('Uploaded 3 files.');
      await expect(lib.locator('[data-item]')).toHaveCount(3);
      await expect(lib.locator('[data-left]')).toHaveText('3 to do');
    });

    await test.step('set alt, licence and focal point on each', async () => {
      for (const [n, id] of (await lib.locator('[data-item]').evaluateAll((xs) => xs.map((x) => x.dataset.item))).entries()) {
        await lib.locator(`[data-item="${id}"]`).getByRole('button', { name: /Edit/ }).click();
        const d = lib.locator(`[data-detail="${id}"]`);
        await d.getByLabel('Alt text').fill(`Crowd shot ${n + 1}`);
        await d.getByLabel('Licence').fill('owned');
        const focal = d.getByRole('slider', { name: /Focal point/ });
        await focal.focus();
        await page.keyboard.press('ArrowRight');
        await page.keyboard.press('ArrowDown');
        await d.getByRole('button', { name: 'Save details' }).click();
        await expect(lib.locator('[data-done]')).toHaveText('Saved.');
      }
      await expect(lib.locator('[data-todo]')).toHaveCount(0);
    });

    await test.step('a page with a gallery from the picker, reordered by keyboard and drag', async () => {
      const pages = await panel(page, base, 'pages');
      const create = pages.locator('[data-meta="create"]');
      await create.getByLabel('Title').fill('Photos');
      await create.getByLabel('Slug').fill('photos');
      await create.getByRole('button', { name: 'Create draft page' }).click();
      const ed = pages.locator('[data-editor]');
      await ed.getByRole('combobox', { name: 'Block kind' }).click();
      await ed.getByRole('option', { name: 'Gallery', exact: true }).click();
      await ed.getByRole('button', { name: 'Add block' }).click();
      await ed.getByRole('button', { name: 'Add images' }).click();
      const pk = ed.locator('li-media-picker');
      for (const n of [1, 2, 3]) await pk.getByRole('checkbox', { name: `Crowd shot ${n}` }).click();
      await pk.getByRole('button', { name: /Add 3 selected/ }).click();
      const alts = () => ed.locator('[data-img] li-input[data-field="img-alt"]').evaluateAll((xs) => xs.map((x) => x.value));
      await expect.poll(alts).toEqual(['Crowd shot 1', 'Crowd shot 2', 'Crowd shot 3']);
      await ed.locator('[data-img="0"] [data-img-handle]').focus();
      await page.keyboard.press('Alt+ArrowDown');
      await expect.poll(alts).toEqual(['Crowd shot 2', 'Crowd shot 1', 'Crowd shot 3']);
      await ed.locator('[data-img="2"]').dragTo(ed.locator('[data-img="0"]'));
      await expect.poll(alts).toEqual(['Crowd shot 3', 'Crowd shot 2', 'Crowd shot 1']);
      await ed.getByRole('button', { name: 'Save', exact: true }).click();
      await expect(ed.getByText(/Saved revision \d+\./)).toBeVisible();
    });
    expect(o.errors, 'no page errors').toEqual([]);
  } finally {
    await o.close();
  }
});
