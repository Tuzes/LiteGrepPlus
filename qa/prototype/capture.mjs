import { chromium } from 'playwright';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';
import {pathToFileURL} from 'node:url';

const output = process.argv[2];
const cases = JSON.parse(await fs.readFile(new URL('./cases.json',import.meta.url)));
const browser = await chromium.launch({channel:'chromium',args:['--no-sandbox']});
try {
  await fs.mkdir(output,{recursive:true});
  for (const [name,[width,height]] of Object.entries(cases.viewports)) {
    const page = await browser.newPage({viewport:{width,height}});
    await page.goto(pathToFileURL(path.resolve('index.html')).href);
    const side = await page.locator('.sidebar').boundingBox();
    const results = await page.locator('#results-panel').boundingBox();
    assert.ok(name === 'desktop' ? results.x > side.x : results.y > side.y);
    await page.screenshot({path:path.join(output,name+'.png')});
    if (name === 'desktop') {
      const first = page.locator('.file-toggle').first();
      await first.click();
      assert.equal(await first.getAttribute('aria-expanded'),'false');
      await first.click();
      const match = page.locator('button.match-line').first();
      await match.dblclick();
      assert.match(await page.locator('#source-title').innerText(),/app.log/);
      await page.screenshot({path:path.join(output,'source.png')});
      await page.locator('#return-to-results').click();
      assert.ok(await match.evaluate(el=>document.activeElement===el));
      await page.locator('#open-settings').click();
      assert.ok(await page.locator('#settings-dialog').isVisible());
      await page.screenshot({path:path.join(output,'settings.png')});
      await page.locator('#settings-dialog [data-close]').click();
      const target=page.locator('[data-id="network"]');
      await page.locator('[data-id="error"] .drag-handle').dragTo(target);
      assert.ok(await page.locator('[data-id="error"]').isVisible());
      await page.screenshot({path:path.join(output,'drag.png')});
    }
    await page.close();
  }
} finally { await browser.close(); }
