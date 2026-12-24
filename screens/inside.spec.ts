// What Prometheus does in the app itself when it is asked to, and the archive.

import { answer, ask, box, expect, test } from './run'
import type { Page } from 'playwright/test'

const side = (page: Page) => page.getByRole('navigation', { name: 'Main' })
const did = (page: Page) => page.getByRole('region', { name: 'What was done in Prometheus' })
/** The words that let the pretend model use a tool. */
const use = (tool: string, inputs: object) => `Use: ${tool}_prometheus ${JSON.stringify(inputs)}`
const chosen = (page: Page, name: string) => side(page).getByRole('button', { name, exact: true })

async function rename(page: Page, name: string) {
  const row = side(page).locator('.chat-row[data-current="true"]')
  await row.hover()
  await row.getByRole('button', { name: /^Options for/ }).click()
  await page.getByRole('button', { name: 'Rename', exact: true }).click()
  await page.getByRole('textbox', { name: 'Chat name' }).fill(name)
  await page.keyboard.press('Enter')
  await expect(chosen(page, name)).toBeVisible()
}

async function talk(page: Page, words: string, name: string) {
  await side(page).getByRole('button', { name: 'New chat' }).click()
  await ask(page, words)
  await expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeAttached()
  await rename(page, name)
}

test('it changes a setting at once, and Undo takes that back', async ({ page, open }) => {
  await open('strata')
  await ask(page, use('change_in', { what: 'setting', name: 'theme', to: 'dark' }))
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect(did(page)).toContainText('Theme: Dark')
  await did(page).getByRole('button', { name: 'Undo' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await expect(did(page)).toContainText('Taken back')
  await expect(did(page).getByRole('button')).toHaveCount(0)

  // what only the person can do has a button that leads there
  await ask(page, use('change_in', { what: 'setting', name: 'programs', to: 'on' }))
  await answer(page).getByRole('button', { name: 'Open settings' }).click()
  await expect(page.getByRole('region', { name: 'Coding agent' }).or(page.locator('#settings-programs'))).toBeInViewport()
})

test('it starts a chat and makes a project, with the way there', async ({ page, open }) => {
  await open('strata')
  await ask(page, use('add_to', { what: 'project', name: 'Garden', text: 'Short lists.' }) + ' then ' + `add_to_prometheus ${JSON.stringify({ what: 'conversation', name: 'Tulips', text: 'Write this: Plant them in October.', project: 'Garden' })}`)
  await expect(did(page)).toContainText('Made a project')
  await expect(did(page)).toContainText('Started a chat')
  await expect(did(page).locator('> div')).toHaveCount(2)
  await did(page).getByRole('button', { name: 'Open', exact: true }).last().click()
  await expect(answer(page)).toContainText('Plant them in October.')
  await expect(page.locator('.question')).toContainText('Written by Prometheus')
  await expect(page.locator('.topbar-title')).toHaveText(/Garden.*Tulips/)
})

test('it shows the list before anything is deleted', async ({ page, open }) => {
  await open('strata')
  for (const name of ['Old one', 'Old two', 'Old three']) await talk(page, name, name)
  await side(page).getByRole('button', { name: 'New chat' }).click()
  await ask(page, use('remove_from', { what: 'conversation', names: ['Old one', 'Old two', 'Old three'], how: 'delete' }))
  const card = page.getByRole('region', { name: 'Needs your OK' }).or(page.locator('.remove-card'))
  await expect(card).toContainText('Delete these 3 chats?')
  await card.getByRole('checkbox', { name: 'Include Old two' }).uncheck()
  await card.getByRole('button', { name: 'Delete 2' }).click()
  await expect(did(page)).toContainText('Deleted 2 chats')
  await expect(did(page).getByRole('button')).toHaveCount(0)
  await expect(chosen(page, 'Old two')).toBeVisible()
  await expect(chosen(page, 'Old one')).toHaveCount(0)

  // put away, and back with Undo
  await ask(page, use('remove_from', { what: 'conversation', names: ['Old two'], how: 'archive' }))
  await page.locator('.remove-card').getByRole('button', { name: 'Archive', exact: true }).click()
  await expect(chosen(page, 'Old two')).toHaveCount(0)
  await did(page).last().getByRole('button', { name: 'Undo' }).click()
  await expect(chosen(page, 'Old two')).toBeVisible()
})

test('the screen finds what models made for it', async ({ page, open }) => {
  await open('strata')
  await ask(page, 'Write this:\n```mermaid Rain\nflowchart TD\n a --> b\n```')
  await expect(answer(page).getByRole('button', { name: /^Rain/ })).toBeVisible()
  await side(page).getByRole('button', { name: 'New chat' }).click()
  await ask(page, use('look_in', { what: 'creations' }))
  await expect(answer(page)).toContainText('"Rain" (diagram, made in')
})

test('a chat, a project and a creation go into the archive and back', async ({ page, open }) => {
  await open('strata')
  await talk(page, 'Write this:\n```mermaid Rain\nflowchart TD\n a --> b\n```', 'Weather')
  await talk(page, 'Hello', 'Letters')
  await side(page).locator('.chat-row', { hasText: 'Letters' }).click({ button: 'right' })
  await page.getByRole('button', { name: 'Archive', exact: true }).click()
  await expect(chosen(page, 'Letters')).toHaveCount(0)
  await expect(page.getByRole('heading', { name: /What are we/ })).toBeVisible()
  await expect(page.getByRole('status').filter({ hasText: '“Letters” is in the archive.' })).toBeVisible()

  await side(page).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('textbox', { name: 'Name' }).fill('Boat')
  await page.getByRole('button', { name: 'Create' }).click()
  await page.getByRole('button', { name: 'Options for Boat' }).last().click()
  await page.getByRole('button', { name: 'Archive', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Projects', level: 1 })).toBeVisible()
  await expect(page.locator('.project-cells')).not.toContainText('Boat')

  await side(page).getByRole('button', { name: 'Creations', exact: true }).click()
  await page.getByRole('button', { name: 'Options for Rain' }).click()
  await page.getByRole('button', { name: 'Archive', exact: true }).click()
  await page.getByRole('button', { name: 'Archive (1)' }).click()

  await expect(page.getByRole('region', { name: 'Projects' })).toContainText('Boat')
  await expect(page.getByRole('region', { name: 'Creations' })).toContainText('Rain')
  await page.getByRole('region', { name: 'Chats' }).getByRole('button', { name: /^Letters/ }).click()
  await expect(page.getByText('This chat is in the archive.')).toBeVisible()
  // writing brings it back
  await box(page).fill('Still there?')
  await box(page).press('Enter')
  await expect(chosen(page, 'Letters')).toBeVisible()
  await expect(page.getByText('This chat is in the archive.')).toHaveCount(0)

  await side(page).getByRole('button', { name: 'Archive (1)' }).click()
  await page.getByRole('button', { name: 'Bring back Boat' }).click()
  await page.getByRole('button', { name: 'Delete Rain' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click()
  await expect(page.getByRole('heading', { name: 'Nothing in the archive' })).toBeVisible()
  await side(page).getByRole('button', { name: 'Creations', exact: true }).click()
  await expect(page.getByText('Nothing here yet')).toBeVisible()
})
