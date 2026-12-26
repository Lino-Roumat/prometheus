// What was made in one conversation is there for the others of its project, and the + links anything to a question.

import type { Page } from 'playwright/test'
import { answer, ask, box, expect, test } from './run'

const side = (page: Page) => page.getByRole('navigation', { name: 'Main' })
const panel = (page: Page) => page.getByRole('complementary', { name: 'Side panel' })
const inside = (page: Page) => panel(page).frameLocator('iframe')
const tree = (page: Page) => side(page).getByRole('group', { name: 'Conversations in Ship' }).locator('.chat-link')
const finished = (page: Page) => expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeAttached({ timeout: 15_000 })
const made = (page: Page) => answer(page).getByRole('button', { name: /^Harbour/ })
const chip = (page: Page) => page.locator('.composer .chip')

const PAGE = '```html Harbour\n<!doctype html>\n<title>Harbour</title>\n<h1>The harbour</h1>\n<p>Three boats</p>\n```'
const change = (old_text: string, new_text: string) => `Use: change_project_file ${JSON.stringify({ name: 'Harbour', old_text, new_text })}`

async function plus(page: Page, what: 'creation' | 'conversation') {
  await page.getByRole('button', { name: 'Add to your message' }).click()
  await page.getByRole('button', { name: `Link a ${what}` }).click()
  return page.getByRole('dialog', { name: `Link a ${what}` })
}

/** A project whose main chat made a page. */
async function ship(page: Page) {
  await side(page).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('dialog').getByLabel('Name').fill('Ship')
  await page.getByRole('dialog').getByRole('button', { name: 'Create' }).click()
  await expect(page.getByRole('heading', { name: 'Ship', level: 1 })).toBeVisible()
  await ask(page, `Write this:\n${PAGE}`)
  await expect(inside(page).getByText('Three boats')).toBeVisible({ timeout: 15_000 })
  await finished(page)
}

async function thread(page: Page, words: string) {
  await side(page).getByRole('button', { name: 'Ship', exact: true }).click()
  await page.getByRole('button', { name: 'New thread' }).click()
  await expect(page.getByText('It knows the instructions and files of the project and what was made in it')).toBeVisible()
  await ask(page, words)
  await finished(page)
}

test('a thread opens and changes the page of the main chat, which shows it at once', async ({ page, open }) => {
  await open('strata')
  await ship(page)
  await thread(page, 'Use: show_project_file {"name":"Harbour"}')
  await expect(inside(page).getByText('Three boats')).toBeVisible()
  await expect(made(page)).toHaveAttribute('aria-pressed', 'true')
  await ask(page, change('Three', 'Four'))
  await expect(inside(page).getByText('Four boats')).toBeVisible({ timeout: 15_000 })
  await finished(page)
  await expect(made(page)).toContainText('Changed and saved: 1 line added, 1 line removed')
  await expect(panel(page)).toContainText('2 of 2')

  // the main chat has the new version, and knows where it came from
  await tree(page).first().click()
  await made(page).click()
  await expect(inside(page).getByText('Three boats')).toBeVisible()
  await panel(page).getByRole('button', { name: 'Newer version' }).click()
  await expect(inside(page).getByText('Four boats')).toBeVisible()
  await expect(panel(page)).toContainText('Changed in “')
  await panel(page).getByRole('button', { name: 'Go there' }).click()

  await answer(page).getByRole('button', { name: 'Undo' }).click()
  await expect(made(page)).toContainText('The change was taken back')
  await tree(page).first().click()
  await made(page).click()
  await expect(inside(page).getByText('Three boats')).toBeVisible()
  await expect(panel(page).getByRole('button', { name: 'Newer version' })).toHaveCount(0)
  // it is one creation, listed once
  await side(page).getByRole('button', { name: 'Creations', exact: true }).click()
  await expect(page.locator('.creations').getByRole('button', { name: 'Harbour', exact: true })).toHaveCount(1)
})

test('a creation is linked from the + in a chat outside of its project', async ({ page, open }) => {
  await open('strata')
  await ship(page)
  await side(page).getByRole('button', { name: 'New chat', exact: true }).click()
  let list = await plus(page, 'creation')
  await list.getByRole('textbox', { name: 'Find a creation' }).fill('plane')
  await expect(list).toContainText('Nothing has that name.')
  await list.getByRole('textbox', { name: 'Find a creation' }).fill('harb')
  await list.getByRole('button', { name: /^Harbour/ }).click()
  await expect(list).toHaveCount(0)
  await expect(chip(page)).toHaveText('Harbour')
  await ask(page, 'Write this:\n```html Harbour\n<<<<<<< SEARCH\n<p>Three boats</p>\n=======\n<p>Nine boats</p>\n>>>>>>> REPLACE\n```')
  await expect(inside(page).getByText('Nine boats')).toBeVisible({ timeout: 15_000 })
  await expect(panel(page)).toContainText('2 of 2')
  await page.locator('.question').getByRole('button', { name: 'Open Harbour' }).click()
  await expect(inside(page).getByText('Three boats')).toBeVisible()

  // the first one is still as it was
  list = await plus(page, 'creation')
  await expect(list.getByRole('button', { name: /^Harbour/ })).toHaveCount(2)
  await list.getByRole('button', { name: /^Harbour ?Page, Ship/ }).click()
  await ask(page, 'hello')
  await finished(page)
  await page.locator('.question').last().getByRole('button', { name: 'Open Harbour' }).click()
  await expect(inside(page).getByText('Three boats')).toBeVisible()
})

test('a conversation is linked, from this project first and from anywhere', async ({ page, open }) => {
  await open('strata')
  await ask(page, 'Write this: The storm comes on Friday.')
  await finished(page)
  await ship(page)
  await thread(page, 'hello')
  const list = await plus(page, 'conversation')
  await expect(list.getByRole('region')).toHaveCount(2)
  await expect(list.getByRole('region', { name: 'In Ship' }).getByRole('button')).toHaveCount(1)
  await list.getByRole('region', { name: 'Everywhere else' }).getByRole('button').click()
  await expect(chip(page)).toHaveCount(1)
  await box(page).fill('When is the storm?')
  await box(page).press('Enter')
  await finished(page)
  const sent = page.locator('.question').last().locator('.chip')
  await sent.click()
  await expect(answer(page)).toContainText('The storm comes on Friday.')
})
