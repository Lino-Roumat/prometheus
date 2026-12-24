import type { Page } from 'playwright/test'
import { answer, ask, expect, test } from './run'

const side = (page: Page) => page.getByRole('navigation', { name: 'Main' })
const pane = (page: Page, n: number) => page.locator('.pane').nth(n)
const box = (page: Page, n: number) => pane(page, n).getByRole('textbox', { name: 'Your message' })
const heads = (page: Page) => page.locator('.pane > header h2')
const recent = (page: Page) => side(page).getByRole('region', { name: 'Recent chats' }).locator('.chat-link')

/** Chats with the names of what was asked in them, the last one open. */
async function chats(page: Page, ...names: string[]) {
  for (const name of names) {
    await side(page).getByRole('button', { name: 'New chat' }).click()
    await ask(page, name)
    await expect(answer(page)).toContainText(`You said: ${name}`)
    await expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeVisible()
    await recent(page).first().dblclick()
    await side(page).getByRole('textbox', { name: 'Name' }).fill(name)
    await page.keyboard.press('Enter')
    await expect(recent(page).first()).toHaveText(name)
  }
}

async function beside(page: Page, name: string) {
  await page.getByRole('button', { name: 'Split screen' }).click()
  await page.getByRole('group', { name: 'Open beside this one' }).or(page.locator('.split-menu')).first().getByRole('button', { name }).click()
}

test('two conversations are used side by side, each with its own words', async ({ page, open }) => {
  await open('strata')
  await chats(page, 'Boats', 'Trains')
  await beside(page, 'Boats')
  await expect(heads(page)).toHaveText(['Trains', 'Boats'])
  const [left, right] = [(await pane(page, 0).boundingBox())!, (await pane(page, 1).boundingBox())!]
  expect(Math.abs(left.width - right.width)).toBeLessThan(2)
  expect(right.x).toBeGreaterThanOrEqual(left.x + left.width - 1)
  // the new one is ready to be written in
  await expect(box(page, 1)).toBeFocused()

  await box(page, 0).fill('slowly')
  await box(page, 1).fill('slowly')
  await box(page, 0).press('Enter')
  await box(page, 1).press('Enter')
  await expect(page.getByRole('button', { name: 'Stop', exact: true })).toHaveCount(2)
  await box(page, 0).fill('for the trains')
  for (const n of [0, 1]) await expect(pane(page, n).getByRole('article').last()).toContainText('word60', { timeout: 20_000 })
  await expect(box(page, 0)).toHaveValue('for the trains')
  await expect(box(page, 1)).toHaveValue('')

  // the title and the list follow the one in use
  await pane(page, 0).getByRole('article').last().click()
  await expect(side(page).locator('[aria-current="page"]')).toHaveText('Trains')
  await pane(page, 1).getByRole('article').last().click()
  await expect(side(page).locator('[aria-current="page"]')).toHaveText('Boats')

  await page.getByRole('button', { name: 'Close Boats' }).click()
  await expect(heads(page)).toHaveCount(0)
  await expect(page.locator('.pane')).toHaveCount(1)
  await expect(page.locator('.topbar-title')).toHaveText('Trains')
  await expect(box(page, 0)).toHaveValue('for the trains')
})

test('three are the most, a chat from the list takes the place in use, and one that is deleted leaves', async ({ page, open }) => {
  await open('strata')
  await chats(page, 'Boats', 'Trains', 'Planes', 'Bikes')
  await beside(page, 'Boats')
  await side(page).getByRole('button', { name: 'Options for Trains' }).click()
  await page.getByRole('button', { name: 'Open beside', exact: true }).click()
  await expect(heads(page)).toHaveText(['Bikes', 'Boats', 'Trains'])
  await expect(page.getByRole('button', { name: 'Three conversations are the most' })).toBeDisabled()
  await side(page).getByRole('button', { name: 'Options for Planes' }).click()
  await expect(page.getByRole('button', { name: 'Rename' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Open beside', exact: true })).toHaveCount(0)
  await page.keyboard.press('Escape')

  // one that is there comes into use, another one takes the place of the one in use
  await recent(page).filter({ hasText: 'Boats' }).click()
  await expect(box(page, 1)).toBeFocused()
  await recent(page).filter({ hasText: 'Planes' }).click()
  await expect(heads(page)).toHaveText(['Bikes', 'Planes', 'Trains'])

  // in a narrow window one is shown, and the names lead to the others
  await page.setViewportSize({ width: 980, height: 700 })
  await expect(page.locator('.pane-talk:visible')).toHaveCount(1)
  await expect(answer(pane(page, 1) as unknown as Page)).toContainText('Planes')
  await page.getByRole('button', { name: 'Trains', exact: true }).last().click()
  await expect(answer(pane(page, 2) as unknown as Page)).toBeVisible()
  await expect(page.locator('.pane-talk:visible')).toHaveCount(1)
  await page.setViewportSize({ width: 1440, height: 900 })
  await expect(page.locator('.pane-talk:visible')).toHaveCount(3)

  await side(page).getByRole('button', { name: 'Options for Trains' }).click()
  await page.getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click()
  await expect(heads(page)).toHaveText(['Bikes', 'Planes'])
  // a new chat has the screen to itself
  await side(page).getByRole('button', { name: 'New chat' }).click()
  await expect(page.locator('.pane')).toHaveCount(0)
})

test('a thread opens beside the main chat, with one panel for what is made in either', async ({ page, open }) => {
  await open('strata')
  await side(page).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('dialog').getByLabel('Name').fill('Video game')
  await page.getByRole('dialog').getByRole('button', { name: 'Create' }).click()
  const map = `Write this: \`\`\`html\n<!doctype html>\n<title>The map</title>\n${'<p>A path.</p>\n'.repeat(12)}\`\`\``
  await ask(page, `Use: start_threads ${JSON.stringify({ threads: [{ name: 'Act one', job: 'slowly' }] })}`)
  await page.getByRole('button', { name: 'Start 1 thread' }).click()
  await page.getByRole('button', { name: 'Open Act one beside this one' }).click()
  await expect(heads(page)).toHaveText(['Main chat', 'Act one'])
  await expect(page.locator('.topbar-title')).toHaveText('Video game')
  // the result comes back while both are on the screen, and the person stays where they are
  await expect(pane(page, 0).getByRole('group', { name: 'Back from the threads' })).toBeVisible({ timeout: 15_000 })
  await expect(side(page).locator('[aria-current="page"]')).toHaveText('Act one')

  await box(page, 1).fill(map)
  await box(page, 1).press('Enter')
  const panel = page.getByRole('complementary')
  await expect(panel).toContainText('The map', { timeout: 15_000 })
  await expect(panel).toHaveCount(1)
  await panel.getByRole('button', { name: 'Close the panel' }).click()
  await expect(page.locator('.pane-talk:visible')).toHaveCount(2)
  await pane(page, 1).getByRole('button', { name: /^The map/ }).click()
  await expect(panel).toContainText('The map')
  await panel.getByRole('button', { name: 'Close the panel' }).click()

  // from the page of the project the main chat comes along
  await page.locator('.topbar-title').getByRole('button', { name: 'Video game' }).click()
  await expect(page.locator('.pane')).toHaveCount(0)
  await side(page).getByRole('button', { name: 'Options for Act one' }).click()
  await page.getByRole('button', { name: 'Open beside the main chat' }).click()
  await expect(heads(page)).toHaveText(['Main chat', 'Act one'])
})
