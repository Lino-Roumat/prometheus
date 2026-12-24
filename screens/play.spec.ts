import { answer, ask, expect, test } from './run'
import type { Page } from 'playwright/test'

async function boat(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: 'Projects' }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('textbox', { name: 'Name' }).fill('Boat')
  await page.getByRole('button', { name: 'Create' }).click()
  await page.getByRole('button', { name: 'Choose a folder' }).click()
  await expect(page.locator('.folder-path')).toContainText('Boat')
}

const uses = (...all: [string, object][]) => `Use: ${all.map(([name, inputs]) => `${name} ${JSON.stringify(inputs)}`).join(' then ')}`
const apps = (page: Page) => answer(page).getByRole('region', { name: 'What you can open' })
const played = (page: Page) => page.evaluate(async () => ((await (await fetch('/api/shell/window')).json()) as { name: string; args: { shows: string } }[]).filter((s) => s.name === 'window').map((s) => s.args.shows))

test('Play opens what the agent made, and it can be closed and found again', async ({ page, open }) => {
  await open('strata')
  await boat(page)
  await ask(page, uses(['write_file', { path: 'index.html', text: '<h1>Sail</h1>' }], ['show_app', { name: 'Boat race', page: 'index.html' }], ['show_app', { name: 'boat race', page: 'index.html' }]))
  await expect(apps(page).getByText('Opens in its own window')).toHaveCount(1, { timeout: 15_000 })
  expect(await played(page)).toEqual([])
  await apps(page).getByRole('button', { name: 'Play boat race' }).click()
  await expect(apps(page).getByRole('status')).toHaveText('It is open')
  expect((await played(page))[0]).toContain('index.html')
  // a screen that begins later knows it is open
  await page.reload()
  await page.getByRole('navigation').getByRole('button', { name: 'Boat', exact: true }).click()
  const all = page.getByRole('region', { name: 'Apps' })
  await expect(all.getByRole('status')).toHaveText('It is open')
  await all.getByRole('button', { name: 'Close boat race' }).click()
  await expect(all.getByRole('status')).toHaveText('Opens in its own window')
  await expect(all.getByRole('button', { name: 'Play boat race' })).toBeVisible()
})

test('an app that breaks says so, and the model can be asked to repair it', async ({ page, open }) => {
  await open('strata')
  await boat(page)
  await ask(page, uses(['write_file', { path: 'game.js', text: "throw new Error('no wind today')" }], ['show_app', { name: 'Race', command: 'node game.js', console: true, internet: true }]))
  await expect(apps(page).getByRole('status')).toHaveText('Opens in a text window and can use the internet', { timeout: 15_000 })
  await apps(page).getByRole('button', { name: 'Play Race' }).click()
  await expect(apps(page).getByRole('alert')).toContainText('no wind today')
  await expect(apps(page).getByRole('button', { name: 'Play Race' })).toBeVisible()
  await apps(page).getByRole('button', { name: 'Ask to repair it' }).click()
  await expect(page.getByRole('article').last()).toContainText('Find the cause and repair it.', { timeout: 15_000 })
  await expect(page.getByRole('region', { name: 'What you can open' }).getByRole('alert')).toHaveCount(0)
})
