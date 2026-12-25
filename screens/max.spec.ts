import type { Page } from 'playwright/test'
import { answer, ask, box, expect, test } from './run'

async function max(page: Page) {
  await page.getByRole('button', { name: 'Reasoning effort' }).click()
  await page.getByRole('button', { name: /^Max / }).click()
  await expect(page.getByRole('button', { name: 'Reasoning effort' })).toContainText('Max')
}

test('with Max it answers many times, and gives the best one', async ({ page, open }) => {
  await open('strata')
  await max(page)
  await ask(page, 'Tries: one | two | three | the right one | five')
  await expect(answer(page).getByText('Press Stop at any time')).toBeVisible()
  await expect(answer(page).getByText('the right one', { exact: true })).toBeVisible({ timeout: 15_000 })
  await expect(answer(page).getByText('Press Stop at any time')).toHaveCount(0)

  // what it did on the way is one click away, and what it thought another one
  await answer(page).getByRole('button', { name: /Worked for/ }).click()
  const row = answer(page).getByRole('button', { name: 'Compared the answers' }).first()
  await expect(answer(page).getByText('Attempt 8 of 8')).toBeVisible()
  await expect(answer(page).getByRole('group', { name: 'Its thoughts' })).toHaveCount(0)
  await row.click()
  await expect(answer(page).getByRole('group', { name: 'Its thoughts' })).toContainText('I compared them.')
})

test('stopping Max gives the best answer so far', async ({ page, open }) => {
  await open('strata')
  await max(page)
  await ask(page, 'slowly Tries: first of them | second')
  await expect(answer(page).getByText('Trying again, attempt 3 of 8').first()).toBeVisible()
  await page.getByRole('button', { name: 'Stop', exact: true }).click()
  await expect(answer(page).getByText('first of them', { exact: true })).toBeVisible()
})

const html = (body: string) => `\`\`\`html\n<!DOCTYPE html>\n<title>Test</title>\n${body}\n\`\`\``
const PAGES = {
  start: html('<h1>right</h1><script>nothing.here()</script>'),
  button: html('<button onclick="begin()">Start</button> right'),
  keys: html('<p>right</p><script>addEventListener("keydown", (e) => { if (e.key === "ArrowLeft") player.move() })</script>'),
  empty: html('<div id="right"></div>'),
  drawing: html('<canvas id="right"></canvas><script>const c = document.querySelector("canvas").getContext("2d")</script>'),
  stuck: html('<h1>right</h1><script>for (;;);</script>'),
}
const GOOD = html('<input autofocus><button onclick="document.querySelector(\'video\')?.play()">Go</button><canvas></canvas><script>const c = document.querySelector("canvas").getContext("2d"); requestAnimationFrame(function draw() { c.fillRect(0, 0, 9, 9); requestAnimationFrame(draw) })</script>')

test.describe(() => {
  // the pages are broken on purpose
  test.use({ broken: true })
  test('pages that break when somebody uses them are found out', async ({ page, open }) => {
    test.setTimeout(120_000)
    await open('strata')
    await max(page)
    await ask(page, `Tries: ${[...Object.values(PAGES), GOOD].join(' | ')}`)
    // the person can go on writing meanwhile
    await box(page).click()
    await expect(answer(page).getByText('Trying out 7 versions of what it made').first()).toBeVisible({ timeout: 20_000 })
    await page.waitForTimeout(2000)
    await page.keyboard.type('still here')
    await expect(box(page)).toHaveValue('still here')
    await expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeVisible({ timeout: 90_000 })
    await answer(page).getByRole('button', { name: /Worked for/ }).click()
    await expect(answer(page).getByText('Tried out 7 versions of what it made, 6 with errors')).toBeVisible()
    await expect(page.locator('.try-out')).toHaveCount(0)
    await expect(page.getByRole('complementary', { name: 'Side panel' }).frameLocator('iframe').getByRole('button', { name: 'Go' })).toBeVisible()
  })
})
