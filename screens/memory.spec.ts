import type { Page } from 'playwright/test'
import { answer, ask, expect, test } from './run'

const side = (page: Page) => page.getByRole('navigation', { name: 'Main' })
const group = (page: Page, name: string) => page.getByRole('region', { name, exact: true })

async function openMemory(page: Page) {
  await side(page).getByRole('button', { name: 'Settings' }).click()
  await group(page, 'Memory').getByRole('button', { name: 'Open' }).click()
  await expect(page.getByRole('heading', { name: 'Memory', level: 1 })).toBeVisible()
}

async function add(page: Page, words: string, where?: string) {
  await page.getByRole('button', { name: 'Add something' }).click()
  await page.getByRole('textbox', { name: 'What to remember' }).fill(words)
  if (where) {
    await page.getByRole('button', { name: /^Where it counts/ }).click()
    await page.getByRole('button', { name: where, exact: true }).click()
  }
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await expect(page.getByText(words)).toBeVisible()
}

test('something remembered is told under the answer, shown, and undone', async ({ page, open }) => {
  await open('ollama')
  await ask(page, 'Learn this: you: You live in Lyon.')
  const step = answer(page).getByRole('button', { name: 'Saved to memory' })
  await expect(step).toBeVisible()
  await expect(answer(page).locator('.nano[data-mood=save]')).toBeVisible()
  await expect(answer(page).getByText('Saving to memory')).toBeVisible()
  await step.click()
  await expect(answer(page).getByRole('listitem')).toHaveText('You live in Lyon.')
  await openMemory(page)
  await expect(group(page, 'About you')).toContainText('You live in Lyon.')
  await expect(group(page, 'About you')).toContainText('From “Softer water waves”, today')

  await side(page).getByRole('button', { name: 'Softer water waves', exact: true }).click()
  await answer(page).getByRole('button', { name: 'Undo' }).click()
  await expect(answer(page).getByText('Removed from memory')).toBeVisible()
  await expect(answer(page).getByRole('button', { name: 'Undo' })).toHaveCount(0)
  await openMemory(page)
  await expect(page.getByText(/^Nothing yet/)).toBeVisible()
})

test('an ordinary answer says nothing about memory', async ({ page, open }) => {
  await open('ollama')
  await ask(page, 'How do tides work?')
  await expect(side(page).getByText('Softer water waves')).toBeVisible()
  await ask(page, 'And why twice a day?')
  await expect(answer(page)).toContainText('You said: And why twice a day?')
  await expect(page.getByText('Saved to memory')).toHaveCount(0)
})

test('the page adds, finds, corrects and deletes, and puts back', async ({ page, open }) => {
  await open('ollama')
  await side(page).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('dialog').getByLabel('Name').fill('Shader')
  await page.getByRole('dialog').getByRole('button', { name: 'Create' }).click()
  await openMemory(page)
  await add(page, 'You use Windows.')
  await add(page, 'Short answers first.', 'How you like answers')
  await add(page, 'The water stays calm.', 'Shader')
  await expect(group(page, 'About you').getByRole('listitem')).toHaveCount(1)
  await expect(group(page, 'How you like answers')).toContainText('Short answers first.')
  await expect(group(page, 'Projects')).toContainText('The water stays calm.')
  await expect(group(page, 'Projects')).toContainText('Added by you, today')

  const find = page.getByRole('textbox', { name: 'Find in memory' })
  await find.fill('shader')
  await expect(page.getByRole('listitem')).toHaveCount(1)
  await find.fill('zebra')
  await expect(page.getByText('Nothing here.')).toBeVisible()
  await find.fill('')

  await group(page, 'About you').getByRole('button', { name: 'Edit' }).click()
  await page.getByRole('textbox', { name: 'What to remember' }).fill('You use Windows 11.')
  await page.keyboard.press('Enter')
  await expect(group(page, 'About you')).toContainText('You use Windows 11.')

  await group(page, 'About you').getByRole('button', { name: 'Delete' }).click()
  await expect(group(page, 'About you')).toHaveCount(0)
  await page.getByRole('status').getByRole('button', { name: 'Undo' }).click()
  await expect(group(page, 'About you')).toContainText('You use Windows 11.')

  await page.getByRole('button', { name: 'Delete everything' }).click()
  await page.getByRole('button', { name: 'Yes, delete it all' }).click()
  await expect(page.getByRole('listitem')).toHaveCount(0)
  await page.getByRole('status').getByRole('button', { name: 'Undo' }).click()
  await expect(page.getByRole('listitem')).toHaveCount(3)
})

test('who can read it is always said, and both switches are kept', async ({ page, open }) => {
  await open('ollama')
  await openMemory(page)
  await expect(page.getByText('Only your local models can read this.')).toBeVisible()
  await page.getByRole('button', { name: 'Change' }).click()
  const share = page.getByRole('switch', { name: 'Share with cloud models' })
  await expect(share).not.toBeChecked()
  await share.click()
  await page.reload()
  await openMemory(page)
  await expect(page.getByText('Your local and cloud models can read this.')).toBeVisible()
  await page.getByRole('button', { name: 'Change' }).click()
  await page.getByRole('switch', { name: 'Remember things' }).click()
  await expect(group(page, 'Memory')).toContainText('kept, but not used')
  await side(page).getByRole('button', { name: 'New chat' }).click()
  await ask(page, 'Learn this: you: You live in Lyon.')
  await expect(answer(page).getByText('Worked for')).toBeVisible()
  await openMemory(page)
  await expect(page.getByText('Memory is off, so no model reads this.')).toBeVisible()
  await expect(page.getByRole('listitem')).toHaveCount(0)
})
