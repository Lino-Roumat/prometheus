import type { Page } from 'playwright/test'
import { answer, ask, expect, pickModel, test } from './run'

const side = (page: Page) => page.getByRole('navigation', { name: 'Main' })
const about = (page: Page) => page.getByRole('complementary', { name: 'About this project' })
const file = (name: string, text: string) => ({ name, mimeType: 'text/plain', buffer: Buffer.from(text) })

async function make(page: Page, name: string) {
  await side(page).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Name').fill(name)
  await dialog.getByRole('button', { name: 'Create' }).click()
  await expect(page.getByRole('heading', { name, level: 1 })).toBeVisible()
}

test('a project is made, and its instructions and files reach the model', async ({ page, open }) => {
  await open('ollama')
  await make(page, 'Learn Spanish')
  await about(page).getByRole('button', { name: 'Edit instructions' }).click()
  await page.getByRole('dialog').getByRole('textbox', { name: 'Instructions' }).fill('Speak slowly.')
  await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('dialog')).toBeHidden()
  await expect(about(page).getByText('Speak slowly.')).toBeVisible()
  await page.locator('aside input[type=file]').setInputFiles([file('verbs.txt', 'ser, estar'), file('nouns.txt', 'casa')])
  await expect(about(page).getByRole('listitem')).toHaveText(['verbs.txt', 'nouns.txt'])

  await ask(page, 'hola')
  await expect(answer(page)).toContainText('You said: hola')
  // the main chat stays on the page of its project, and is the project in the list of chats
  await expect(page.locator('.topbar-title')).toContainText('Learn Spanish')
  await expect(page.getByRole('heading', { name: 'Learn Spanish', level: 1 })).toBeVisible()
  await expect(side(page).getByRole('region', { name: 'Recent chats' }).getByRole('button')).toHaveText(['Learn Spanish'])

  await about(page).getByText('nouns.txt').hover()
  await about(page).getByRole('button', { name: 'Remove nouns.txt' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click()
  await expect(about(page).getByRole('listitem')).toHaveCount(1)
  await page.reload()
  await side(page).getByRole('button', { name: 'Projects', exact: true }).click()
  await expect(page.locator('.project-cells').getByRole('button', { name: 'Learn Spanish' })).toContainText('1 chat, 1 file')
})

test('its look, name and place in the list are chosen', async ({ page, open }) => {
  await open('ollama')
  await make(page, 'Shader')
  await page.getByRole('button', { name: 'Change the icon' }).click()
  await page.getByRole('button', { name: 'Rocket' }).click()
  await page.getByRole('button', { name: 'Violet' }).click()
  await expect(page.getByRole('button', { name: 'Violet' })).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('Escape')
  await expect(page.locator('.look-button .tile')).toHaveCSS('background-color', 'rgb(115, 72, 196)')

  await page.getByRole('button', { name: 'Options for Shader' }).click()
  await page.getByRole('button', { name: 'Edit name' }).click()
  await page.getByRole('dialog').getByLabel('Name').fill('Minecraft shader')
  await page.getByRole('dialog').getByLabel('What it is about').fill('Water and light')
  await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('Water and light')).toBeVisible()
  await page.getByRole('button', { name: 'Options for Minecraft shader' }).click()
  await page.getByRole('button', { name: 'Pin', exact: true }).click()
  await expect(side(page).getByRole('region', { name: 'Pinned projects' })).toContainText('Minecraft shader')

  await make(page, 'Garden')
  await side(page).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.getByRole('textbox', { name: 'Find a project' }).fill('light')
  await expect(page.locator('.project-cells > button')).toHaveCount(1)
})

test('chats move into a project, and stay when it is deleted', async ({ page, open }) => {
  await open('ollama')
  await make(page, 'Sea')
  await side(page).getByRole('button', { name: 'New chat' }).click()
  await ask(page, 'tides')
  await expect(answer(page)).toContainText('You said: tides')
  await side(page).getByRole('button', { name: 'Softer water waves', exact: true }).hover()
  await side(page).getByRole('button', { name: 'Options for Softer water waves' }).click()
  await page.getByRole('button', { name: 'Move to a project' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Sea' }).click()
  await page.locator('.topbar-title').getByRole('button', { name: 'Sea' }).click()
  await expect(page.getByRole('region', { name: 'Threads', exact: true }).getByRole('listitem')).toHaveText([/Softer water waves.*Today/])

  await page.getByRole('button', { name: 'Options for Sea' }).click()
  await page.getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click()
  await expect(page.getByRole('heading', { name: 'Projects', level: 1 })).toBeVisible()
  await side(page).getByRole('button', { name: 'Softer water waves', exact: true }).click()
  await expect(answer(page)).toContainText('You said: tides')
})

test('files too long for the model are said to be read in part', async ({ page, open }) => {
  await open('ollama')
  await make(page, 'Archive')
  await page.locator('aside input[type=file]').setInputFiles(file('long.txt', 'A line about the sea and its tides.\n'.repeat(4000)))
  await expect(about(page).getByRole('listitem')).toHaveCount(1)
  await ask(page, 'what is it about?')
  await expect(answer(page).getByText(/only the parts closest to your question were read/)).toBeVisible()
})

test('a project goes on with the model last used in it', async ({ page, open }) => {
  await open('ollama,lmstudio')
  const model = page.getByRole('button', { name: 'Choose a model' })
  await pickModel(page, 'gemma3')
  await make(page, 'Quiet')
  await pickModel(page, 'Mistral Small')
  await ask(page, 'hello')
  await expect(answer(page)).toContainText('You said: hello')
  await page.getByRole('button', { name: 'New thread' }).click()
  await expect(model).toContainText('Mistral Small')
  await side(page).getByRole('button', { name: 'New chat' }).click()
  await expect(model).toContainText('gemma3')
})
