import { answer, ask, box, expect, test } from './run'
import type { Page } from 'playwright/test'
import { CALMER, GUIDE, PLAYGROUND, WATER } from './pieces'

const panel = (page: Page) => page.getByRole('complementary', { name: 'Side panel' })
const card = (page: Page, name: string) => answer(page).getByRole('button', { name })
export const write = (page: Page, text: string) => ask(page, `Write this:\n${text}`)
const finished = (page: Page) => expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeVisible({ timeout: 15_000 })

test('a web page opens beside the chat and really runs', async ({ page, open }) => {
  await open('strata')
  await write(page, PLAYGROUND)
  await expect(panel(page)).toBeVisible()
  await finished(page)
  await expect(card(page, 'Wave playground')).toHaveAttribute('aria-pressed', 'true')
  const inside = panel(page).frameLocator('iframe')
  await expect(inside.getByText('Height 5')).toBeVisible()
  await inside.getByRole('slider', { name: 'Wave height' }).fill('9')
  await expect(inside.getByText('Height 9')).toBeVisible()
  await expect(panel(page)).toContainText('Sealed off from your files, your chats and the internet.')
  await expect(panel(page)).not.toContainText('blocked here')
  // its code is never shown in the answer
  await expect(answer(page)).not.toContainText('<!doctype html>')
})

test('older versions, and back to the latest', async ({ page, open }) => {
  await open('strata')
  await write(page, WATER)
  await finished(page)
  await expect(panel(page).getByRole('group', { name: 'Versions' })).toHaveCount(0)
  await write(page, CALMER)
  await finished(page)
  await expect(panel(page)).toContainText('2 of 2')
  await expect(panel(page)).toContainText('* 0.03')
  await panel(page).getByRole('button', { name: 'Older version' }).click()
  await expect(panel(page)).toContainText('1 of 2')
  await expect(panel(page)).toContainText('* 0.06')
  await panel(page).getByRole('button', { name: 'Back to the latest' }).click()
  await expect(panel(page)).toContainText('* 0.03')
  // the card of the first answer opens the first version
  await page.getByRole('article').first().getByRole('button', { name: 'water.glsl' }).click()
  await expect(panel(page)).toContainText('You are looking at an older version.')
})

test('copy and save', async ({ page, open }) => {
  const address = await open('strata')
  await write(page, GUIDE)
  await finished(page)
  await expect(panel(page).getByRole('heading', { name: 'The three layers' })).toBeVisible()
  await expect(panel(page).getByRole('figure')).toContainText('float h')
  await panel(page).getByRole('button', { name: 'Copy', exact: true }).first().click()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain('## The three layers')
  await panel(page).getByRole('button', { name: 'Save to your PC' }).click()
  await expect(panel(page).getByRole('button', { name: 'Saved' })).toBeVisible()
  const asked = await (await page.request.get(`${address}/api/shell/save_text`)).json()
  expect(asked.at(-1)).toMatchObject({ name: 'save_text', args: { name: 'How the waves work.md' } })
  expect(asked.at(-1).args.text).toContain('## The three layers')
})

test('closing it is respected, and each chat keeps its own', async ({ page, open }) => {
  await open('strata')
  await expect(page.getByRole('button', { name: 'Open side panel' })).toHaveCount(0)
  await ask(page, 'hello')
  await finished(page)
  await expect(panel(page)).toHaveCount(0)
  await write(page, WATER + '\nword'.repeat(150))
  await expect(panel(page)).toBeVisible()
  await panel(page).getByRole('button', { name: 'Close the panel' }).click()
  await finished(page)
  await expect(panel(page)).toHaveCount(0)
  await card(page, 'water.glsl').click()
  await expect(panel(page)).toBeVisible()
  await page.getByRole('button', { name: 'New chat' }).click()
  await ask(page, 'another')
  await finished(page)
  await expect(panel(page)).toHaveCount(0)
})

test('a stopped page says it is not finished', async ({ page, open }) => {
  await open('strata')
  await write(page, PLAYGROUND.replace(/\n```\n$/, '\n' + '<!-- more -->\n'.repeat(400)))
  await expect(panel(page)).toContainText('It opens as soon as it is written.')
  await page.getByRole('button', { name: 'Stop' }).click()
  await expect(panel(page)).toContainText('this may be incomplete')
  await expect(card(page, 'Wave playground')).toContainText('not finished')
})

test('a page that never stops working does not block the app', async ({ page, open }) => {
  await open('strata')
  await write(page, '```html Stuck\n<!doctype html>\n<p>x</p>\n<script>while (true) {}</script>\n```')
  await finished(page)
  await expect(panel(page).locator('iframe')).toBeAttached()
  await page.waitForTimeout(500)
  await panel(page).getByRole('button', { name: 'Close the panel' }).click({ timeout: 2000 })
  await expect(panel(page)).toHaveCount(0)
  await ask(page, 'still there?')
  await expect(answer(page)).toContainText('still there?')
})

test('things many pages count on work inside', async ({ page, open }) => {
  await open('strata')
  await write(page, `\`\`\`html Notes
<!doctype html>
<form onsubmit="event.preventDefault(); localStorage.setItem('a', a.value); localStorage.b = 2; out.textContent = localStorage.getItem('a') + localStorage.length; alert('Kept')">
<input id="a" aria-label="Note" value="milk"><button>Keep</button></form><output id="out"></output>
<a href="https://example.com">Away</a>
\`\`\``)
  await finished(page)
  const inside = panel(page).frameLocator('iframe')
  await inside.getByRole('button', { name: 'Keep' }).click()
  await expect(inside.getByText('milk2')).toBeVisible()
  await expect(inside.getByRole('alert')).toHaveText('Kept')
  await inside.getByRole('link', { name: 'Away' }).click()
  await expect(inside.getByText('milk2')).toBeVisible()
})

test('in a small window the panel covers the chat', async ({ page, open }) => {
  await page.setViewportSize({ width: 960, height: 640 })
  await open('strata')
  await write(page, WATER)
  await expect(panel(page)).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Your message' })).toBeHidden()
  await panel(page).getByRole('button', { name: 'Close the panel' }).click()
  await expect(page.getByRole('textbox', { name: 'Your message' })).toBeVisible()
})

const list = (page: Page, name: string) => panel(page).getByRole('region', { name })

test('it opens in any chat and leads back to each question', async ({ page, open }) => {
  await open('strata')
  await ask(page, 'About rivers' + '\nmore'.repeat(60))
  await finished(page)
  await page.getByRole('button', { name: 'Open side panel' }).click()
  await expect(panel(page).getByRole('heading', { name: 'In this chat' })).toBeVisible()
  await expect(panel(page).getByRole('region')).toHaveCount(1)
  await ask(page, 'About mountains' + '\nmore'.repeat(60))
  await finished(page)
  await expect(list(page, 'Your questions').getByRole('button')).toHaveText(['About rivers', 'About mountains'])
  await expect(page.locator('.bubble').first()).not.toBeInViewport()
  await list(page, 'Your questions').getByRole('button', { name: 'About rivers' }).click()
  await expect(page.locator('.bubble').first()).toBeInViewport()

  // in a small window there is no room for both: the chat stays, and the panel lies over it when it is asked for
  await page.setViewportSize({ width: 960, height: 640 })
  await expect(box(page)).toBeVisible()
  await expect(panel(page)).toHaveCount(0)
  await page.getByRole('button', { name: 'Open side panel' }).click()
  await expect(box(page)).toBeHidden()
  await list(page, 'Your questions').getByRole('button', { name: 'About mountains' }).click()
  await expect(box(page)).toBeVisible()
  await expect(page.locator('.bubble').last()).toBeInViewport()
  await page.getByRole('button', { name: 'Open side panel' }).click()
  await list(page, 'Your questions').getByRole('button', { name: 'About rivers' }).click()
  await expect(page.locator('.bubble').first()).toBeInViewport()
  // with room again, it is there as the person left it
  await page.setViewportSize({ width: 1440, height: 900 })
  await expect(panel(page)).toBeVisible()
})

test('it lists what was written and added, and opens each', async ({ page, open }) => {
  await open('strata')
  await page.locator('input[type=file]').setInputFiles([
    { name: 'notes.md', mimeType: 'text/markdown', buffer: Buffer.from('# Tides\n\nTwice a day.') },
    { name: 'plain.txt', mimeType: 'text/plain', buffer: Buffer.from('Only words') },
  ])
  await write(page, WATER)
  await finished(page)
  await write(page, CALMER)
  await finished(page)
  await panel(page).getByRole('button', { name: 'Show everything in this chat' }).click()
  await expect(list(page, 'Written here').getByRole('button')).toHaveText(['water.glslCode, 2 versions'])
  await list(page, 'Files you added').getByRole('button', { name: 'notes.md' }).click()
  await expect(panel(page).getByRole('heading', { name: 'Tides' })).toBeVisible()
  await panel(page).getByRole('button', { name: 'Show everything in this chat' }).click()
  await list(page, 'Files you added').getByRole('button', { name: 'plain.txt' }).click()
  await expect(panel(page)).toContainText('Only words')
  // closed and opened again, it is where it was
  await panel(page).getByRole('button', { name: 'Close the panel' }).click()
  await page.getByRole('button', { name: 'Open side panel' }).click()
  await expect(panel(page)).toContainText('Only words')
  await panel(page).getByRole('button', { name: 'Show everything in this chat' }).click()
  await list(page, 'Written here').getByRole('button').click()
  await expect(panel(page)).toContainText('2 of 2')
})

test('the message box keeps its buttons inside beside the panel', async ({ page, open }) => {
  await open('strata')
  await write(page, WATER)
  await finished(page)
  for (const width of [1060, 1120, 1200]) {
    await page.setViewportSize({ width, height: 700 })
    const [outer, send] = [await page.locator('.dock .composer').boundingBox(), await page.getByRole('button', { name: 'Send', exact: true }).boundingBox()]
    expect(send!.x + send!.width).toBeLessThanOrEqual(outer!.x + outer!.width)
  }
})
