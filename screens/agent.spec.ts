import { answer, ask, box, expect, test } from './run'
import type { Page } from 'playwright/test'

/** Makes a project with the pretend boat as its folder, and opens its page. */
async function boat(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: 'Projects' }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('textbox', { name: 'Name' }).fill('Boat')
  await page.getByRole('button', { name: 'Create' }).click()
  await page.getByRole('button', { name: 'Choose a folder' }).click()
  await expect(page.locator('.folder-path')).toContainText('Boat')
}

type Use = [string, object]
const written = ([name, inputs]: Use) => `${name} ${JSON.stringify(inputs)}`
/** One after the other, and those in a list at the same time. */
const uses = (...all: (Use | Use[])[]) => `Use: ${all.map((u) => (Array.isArray(u[0]) ? (u as Use[]).map(written).join(' + ') : written(u as Use))).join(' then ')}`
const sail = { path: 'src/sail.js', old_text: 'height = 4', new_text: 'height = 6' }

test('the agent changes files, says what changed, and all of it can be undone', async ({ page, open }) => {
  await open('strata')
  await boat(page)
  await ask(page, uses(['list_files', {}], [['read_file', { path: 'src/sail.js' }], ['read_file', { path: 'README.md' }]], ['edit_file', sail], ['write_file', { path: 'docs/how.md', text: 'Pull the rope.\n' }]))
  const changed = answer(page).getByRole('region', { name: 'What changed' })
  await expect(changed.getByRole('listitem')).toHaveText(['Newdocs/how.mdOpen', 'Changedsrc/sail.js'], { timeout: 15_000 })
  await expect(changed.getByRole('button', { name: /^Open/ })).toHaveCount(1)
  await changed.getByRole('button', { name: 'Open how.md' }).click()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await changed.getByRole('button', { name: /sail\.js/ }).click()
  await expect(changed.locator('.diff .added')).toHaveText('+export const height = 6\n')
  const [row, diff] = [await changed.getByRole('button', { name: /sail\.js/ }).boundingBox(), await changed.locator('.diff').boundingBox()]
  expect(row!.height).toBeLessThan(60)
  expect(diff!.y).toBeGreaterThanOrEqual(row!.y + row!.height)

  await answer(page).getByRole('button', { name: /Worked for/ }).click()
  const steps = answer(page).locator('.steps')
  await expect(steps.getByText('Read sail.js and README.md')).toBeVisible()
  await expect(steps.getByText('Saved a copy of the project')).toHaveCount(1)
  await steps.getByRole('button', { name: 'Changed sail.js' }).click()
  await expect(steps.locator('.diff .removed')).toHaveText('-export const height = 4\n')

  await changed.getByRole('button', { name: 'Undo all changes' }).click()
  await expect(answer(page).getByText('All changes undone.')).toBeVisible()
  await answer(page).getByRole('button', { name: 'Bring them back' }).click()
  await expect(changed.getByRole('listitem')).toHaveCount(2)

  // the side panel lists the files the chat changed
  const panel = page.getByRole('complementary', { name: 'Side panel' })
  await page.getByRole('button', { name: 'Open side panel' }).click()
  await panel.getByRole('button', { name: 'This chat' }).click()
  const files = panel.getByRole('region', { name: 'Changed in the project' })
  await expect(files.getByRole('button')).toHaveText(['sail.jsChanged', 'how.mdNew'])
  await files.getByRole('button', { name: 'sail.js' }).click()
  await expect(panel.locator('.diff .added')).toHaveText('+export const height = 6\n')

  // a later answer changed the same file, so undoing the first one asks
  await ask(page, uses(['edit_file', { ...sail, old_text: 'height = 6', new_text: 'height = 9' }]))
  await expect(answer(page).getByRole('region', { name: 'What changed' })).toBeVisible({ timeout: 15_000 })
  await expect(panel.locator('.diff .added')).toHaveText('+export const height = 9\n')
  await panel.getByRole('button', { name: 'The change before' }).click()
  await expect(panel.locator('.diff .added')).toHaveText('+export const height = 6\n')
  await page.getByRole('article').first().getByRole('button', { name: 'Undo all changes' }).click()
  const question = page.getByRole('dialog')
  await expect(question.getByRole('listitem')).toHaveText(['src/sail.js'])
  await question.getByRole('button', { name: 'Keep mine, undo the rest' }).click()
  await expect(page.getByText('Undone, except sail.js, which you changed yourself.')).toBeVisible()
})

test('it asks before risky steps and does as it is told', async ({ page, open }) => {
  await open('strata')
  await boat(page)
  await ask(page, uses(
    ['delete', { path: 'src/old.js', why: 'Nothing in the boat uses it any more.' }],
    ['delete', { path: 'src/older.js', why: 'It is old.' }],
    ['run', { command: 'echo $INTERNET', why: 'download the parts', internet: true }],
    ['read_file', { path: '.env' }],
  ))
  const card = answer(page).getByRole('region', { name: 'Needs your approval' })
  await expect(card.getByRole('heading')).toHaveText('Delete old.js?', { timeout: 15_000 })
  await expect(answer(page).getByRole('status')).toHaveText('Needs your approval')
  await expect(card.getByText('Yes, the file comes back')).toBeVisible()
  await expect(page.getByRole('navigation').getByRole('img', { name: 'Needs your approval' })).toBeVisible()

  // it still asks after the person looked elsewhere
  await page.getByRole('button', { name: 'Settings' }).click()
  await page.getByRole('navigation').getByRole('button', { name: /^Boat/ }).click()
  await page.getByRole('button', { name: 'The main chat needs you' }).click()
  await card.getByRole('button', { name: 'Delete', exact: true }).click()

  await expect(card.getByRole('heading')).toHaveText('Delete older.js?')
  await expect(box(page)).toHaveAttribute('placeholder', 'Or say what to do instead')
  await box(page).fill('I still need that one')
  await page.getByRole('button', { name: 'Send' }).click()

  await expect(card.getByRole('heading')).toHaveText('Let a command use the internet?')
  await expect(card.locator('code')).toHaveText('echo $INTERNET')
  await card.getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(card.getByRole('heading')).toHaveText('Open a file with passwords?')
  await card.getByRole('button', { name: 'Don’t allow' }).click()

  await expect(answer(page).getByText('They said: I still need that one')).toBeVisible({ timeout: 15_000 })
  await expect(box(page)).toHaveValue('')
  await expect(answer(page).getByRole('region', { name: 'What changed' }).getByRole('listitem')).toHaveText(['Deletedsrc/old.js'])
  await answer(page).getByRole('button', { name: /Worked for/ }).click()
  const steps = answer(page).locator('.steps')
  await expect(steps.getByText('You said no to deleting older.js, it is kept')).toBeVisible()
  await expect(steps.getByText('You said no to opening .env')).toBeVisible()
  await steps.getByRole('button', { name: 'Download the parts' }).click()
  await expect(steps.locator('.output')).toHaveText('yes')
})

test('programs are run only after they were turned on', async ({ page, open }) => {
  await open('strata,closed')
  await boat(page)
  const run = uses(['run', { command: 'echo ready', why: 'Say hello' }])
  await ask(page, run)
  await expect(answer(page).getByText('There is no tool called "run"')).toBeVisible({ timeout: 15_000 })
  await page.locator('.topbar-title').getByRole('button', { name: 'Boat' }).click()
  await page.getByRole('button', { name: 'Turn on' }).click()
  await expect(page.getByRole('button', { name: 'Turn on' })).toHaveCount(0)
  await ask(page, run)
  await expect(answer(page).getByText('Ended well')).toBeVisible({ timeout: 15_000 })
  // a command that changed nothing leaves nothing to undo
  await expect(page.getByRole('region', { name: 'What changed' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Settings' }).click()
  const row = page.getByRole('switch', { name: 'Let models run programs' })
  await expect(row).toBeChecked()
  await row.click()
  await expect(row).not.toBeChecked()
})

test('the steps distinguish a reused read from a second disk read', async ({ page, open }) => {
  await open('strata')
  await boat(page)
  const read: Use = ['read_file', { path: 'src/sail.js' }]
  await ask(page, uses([read, read]))
  await answer(page).getByRole('button', { name: /Worked for/ }).click()
  const steps = answer(page).locator('.steps')
  await steps.getByRole('button', { name: /Read sail.js · Reused one result/ }).click()
  await expect(steps.locator('.step-more .step')).toHaveCount(2)
})
