// The files of a project: the person opens them, and a model shows and changes them.

import type { Page } from 'playwright/test'
import { answer, ask, expect, test } from './run'

const side = (page: Page) => page.getByRole('navigation', { name: 'Main' })
const about = (page: Page) => page.getByRole('complementary', { name: 'About this project' })
const panel = (page: Page) => page.getByRole('complementary', { name: 'Side panel' })
/** Its card. The steps of an answer that is still being written name the file too, further on in the line. */
const card = (page: Page, name: string) => answer(page).getByRole('button', { name: new RegExp(`^${name.replace('.', '\\.')}`) })
const finished = (page: Page) => expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeAttached({ timeout: 15_000 })

const ROADMAP = `<!doctype html><html><head><title>Plan</title><link rel="stylesheet" href="look.css"></head><body>
<h1>Roadmap</h1>
<ul><li>Act 1: the harbour</li><li>Act 2: the storm</li></ul>
<button id="mark"></button>
<script>mark.textContent = localStorage.done || 'Mark as done'; mark.onclick = () => { mark.textContent = localStorage.done = 'Done' }</script>
</body></html>`
const FILES = [
  ['roadmap.html', ROADMAP], ['look.css', 'h1 { color: rgb(1, 2, 3); }'], ['Act 1.md', '# The harbour\n\nA **small** boat leaves.\n'], ['notes.txt', 'Ask Ada.'],
].map(([name, text]) => ({ name: name!, mimeType: 'text/plain', buffer: Buffer.from(text!) }))

async function ship(page: Page) {
  await side(page).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('dialog').getByLabel('Name').fill('Ship')
  await page.getByRole('dialog').getByRole('button', { name: 'Create' }).click()
  await page.locator('aside input[type=file]').setInputFiles(FILES)
  await expect(about(page).getByRole('listitem')).toHaveCount(4)
}

test('a file opens from the page of its project, and a page in it really runs', async ({ page, open }) => {
  await open('strata')
  await ship(page)
  await about(page).getByRole('button', { name: 'Open roadmap.html' }).click()
  const file = page.getByRole('region', { name: 'roadmap.html' })
  const inside = file.frameLocator('iframe')
  const saved = page.waitForResponse((r) => r.request().postData()?.includes('"done"') ?? false)
  await inside.getByRole('button', { name: 'Mark as done' }).click()
  await expect(inside.getByRole('button', { name: 'Done', exact: true })).toBeVisible()
  await saved
  // it looks the way the file beside it says
  await expect(inside.getByRole('heading', { name: 'Roadmap' })).toHaveCSS('color', 'rgb(1, 2, 3)')
  // there is no chat to ask here
  await expect(file.getByRole('button', { name: 'Change something in it' })).toHaveCount(0)
  await file.getByRole('button', { name: 'Back to Ship' }).click()
  await about(page).getByRole('button', { name: 'Open Act 1.md' }).click()
  await expect(page.getByRole('heading', { name: 'The harbour' })).toBeVisible()
  await expect(page.locator('strong')).toHaveText('small')
  await page.getByRole('button', { name: 'Back to Ship' }).click()
  // what was done in the page is still there
  await about(page).getByRole('button', { name: 'Open roadmap.html' }).click()
  await expect(inside.getByRole('button', { name: 'Done', exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Back to Ship' }).click()
  await expect(page.getByRole('heading', { name: 'Ship', level: 1 })).toBeVisible()
})

test('a file opens beside the chat, and leads back to the project', async ({ page, open }) => {
  await open('strata')
  await ship(page)
  await ask(page, 'hello')
  await finished(page)
  await page.getByRole('button', { name: 'Open side panel' }).click()
  await panel(page).getByRole('button', { name: 'Project', exact: true }).click()
  await panel(page).getByRole('button', { name: 'Open roadmap.html' }).click()
  await expect(panel(page).frameLocator('iframe').getByRole('heading', { name: 'Roadmap' })).toBeVisible()
  await panel(page).getByRole('button', { name: 'Back to the project' }).click()
  await panel(page).getByRole('button', { name: 'Open notes.txt' }).click()
  await expect(panel(page)).toContainText('Ask Ada.')
})

test('a model shows a file, changes it and saves it, and Undo takes that back', async ({ page, open }) => {
  await open('strata')
  await ship(page)
  await ask(page, 'Use: show_project_file {"name":"roadmap.html"}')
  const inside = panel(page).frameLocator('iframe')
  await expect(inside.getByRole('listitem')).toHaveText(['Act 1: the harbour', 'Act 2: the storm'])
  await finished(page)
  await expect(card(page, 'roadmap.html')).toHaveAttribute('aria-pressed', 'true')
  await expect(panel(page).getByRole('group', { name: 'Versions' })).toHaveCount(0)

  await ask(page, `Use: change_project_file ${JSON.stringify({ name: 'roadmap.html', old_text: '<li>Act 2: the storm</li>', new_text: '<li>Act 2: the calm</li>\n<li>Act 3: the island</li>' })}`)
  await expect(inside.getByRole('listitem')).toHaveText(['Act 1: the harbour', 'Act 2: the calm', 'Act 3: the island'])
  await finished(page)
  await expect(card(page, 'roadmap.html')).toContainText('Changed and saved: 2 lines added, 1 line removed')
  await expect(panel(page)).toContainText('2 of 2')
  // how it was before can still be seen
  await panel(page).getByRole('button', { name: 'Older version' }).click()
  await expect(inside.getByRole('listitem')).toHaveCount(2)
  await expect(panel(page)).toContainText('You are looking at an older version.')
  await panel(page).getByRole('button', { name: 'Back to the latest' }).click()
  await expect(inside.getByRole('listitem')).toHaveCount(3)

  await answer(page).getByRole('button', { name: 'Undo' }).click()
  await expect(card(page, 'roadmap.html')).toContainText('The change was taken back')
  await expect(inside.getByRole('listitem')).toHaveText(['Act 1: the harbour', 'Act 2: the storm'])
  await expect(answer(page).getByRole('button', { name: 'Undo' })).toHaveCount(0)

  // the project keeps it, also for a new start
  await page.reload()
  await side(page).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.locator('.project-cells').getByRole('button', { name: 'Ship' }).click()
  await about(page).getByRole('button', { name: 'Remove roadmap.html' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click()
  await side(page).getByRole('region', { name: 'Recent chats' }).getByRole('button', { name: 'Ship', exact: true }).click()
  await page.getByRole('button', { name: /Main chat/ }).first().click()
  await expect(card(page, 'roadmap.html')).toBeDisabled()
  await expect(card(page, 'roadmap.html')).toContainText('No longer in the project')
})

test('a change is asked for beside the file itself', async ({ page, open }) => {
  const address = await open('strata')
  await ship(page)
  await ask(page, 'Use: show_project_file {"name":"notes.txt"}')
  await expect(panel(page)).toContainText('Ask Ada.')
  await finished(page)
  await panel(page).getByRole('button', { name: 'Change something in it' }).click()
  await panel(page).getByRole('textbox').fill('Use: change_project_file {"name":"notes.txt","text":"Ask Bo."}')
  await panel(page).getByRole('textbox').press('Enter')
  await expect(panel(page)).toContainText('Ask Bo.')
  await finished(page)
  await expect(card(page, 'notes.txt')).toContainText('Changed and saved')
  // the model was told which file was meant
  const { chats } = await (await page.request.post(`${address}/api/call/start`, { data: {} })).json()
  const { messages } = await (await page.request.post(`${address}/api/call/chat`, { data: { id: chats[0].id } })).json()
  expect(messages.at(-2).body).toContain('notes.txt”\n```')
})
