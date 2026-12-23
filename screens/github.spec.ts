import { answer, ask, expect, test } from './run'
import type { Page } from 'playwright/test'

const dialog = (page: Page) => page.getByRole('dialog')
const section = (page: Page) => page.getByRole('region', { name: 'GitHub', exact: true })
const card = (page: Page) => answer(page).getByRole('region', { name: 'Needs your approval' })
const uses = (...all: [string, object][]) => `Use: ${all.map(([name, inputs]) => `${name} ${JSON.stringify(inputs)}`).join(' then ')}`

/** Types the code on the pretend GitHub and chooses the repositories there. */
async function connect(page: Page) {
  await expect(dialog(page).getByRole('status', { name: 'Your code' })).toHaveText('WDJB-MJHT')
  await dialog(page).getByRole('button', { name: 'Copy the code and open GitHub' }).click()
  await expect(dialog(page).getByText('Waiting for you to finish on GitHub')).toBeVisible()
  await expect(dialog(page).getByRole('heading')).toHaveText('Choose your repositories')
  await expect(dialog(page).getByText('None chosen yet.')).toBeVisible()
  await dialog(page).getByRole('button', { name: 'Choose on GitHub' }).click()
  await expect(dialog(page).getByRole('listitem')).toHaveText(['lino/boat', 'lino/pier'])
  await dialog(page).getByRole('button', { name: 'Done' }).click()
}

/** A project with the pretend repository in its folder. */
async function boat(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: 'Projects' }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('textbox', { name: 'Name' }).fill('My boat')
  await page.getByRole('button', { name: 'Create' }).click()
  await section(page).getByRole('button', { name: 'Connect' }).click()
  await connect(page)
  await section(page).getByRole('button', { name: 'Choose a repository' }).click()
  await dialog(page).getByRole('textbox', { name: 'Find a repository' }).fill('boat')
  await expect(dialog(page).getByRole('radio')).toHaveCount(1)
  await dialog(page).getByRole('radio', { name: 'lino/boat' }).click()
  await expect(dialog(page).getByText('A new folder named “boat” is made there.')).toBeVisible()
  await dialog(page).getByRole('button', { name: 'Choose where it goes' }).click()
  await expect(section(page).getByText('On the main version')).toBeVisible()
}

test('GitHub is connected in Settings with a code, and disconnected again', async ({ page, open, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await open('strata,github')
  await page.getByRole('button', { name: 'Settings' }).click()
  const row = page.getByRole('group', { name: 'GitHub' })
  // closing the window with the code stops the waiting, and a new one can be asked for
  await row.getByRole('button', { name: 'Connect' }).click()
  await dialog(page).getByRole('button', { name: 'Cancel' }).click()
  await expect(dialog(page)).toHaveCount(0)
  await row.getByRole('button', { name: 'Connect' }).click()
  await connect(page)
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('WDJB-MJHT')
  await expect(row).toContainText('Connected as lino.')
  await row.getByRole('button', { name: 'Repositories' }).click()
  await expect(dialog(page).getByRole('listitem')).toHaveCount(2)
  await page.keyboard.press('Escape')
  await row.getByRole('button', { name: 'Disconnect' }).click()
  await dialog(page).getByRole('button', { name: 'Disconnect' }).click()
  await expect(row.getByRole('button', { name: 'Connect' })).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a project works on a repository, and the person decides what is sent', async ({ page, open }) => {
  test.slow() // three answers and a download
  const address = await open('strata,github')
  await boat(page)
  await expect(page.locator('.folder-path')).toContainText('boat')
  await expect(section(page).getByText('Nothing waiting to be sent')).toBeVisible()
  await section(page).getByRole('button', { name: 'Get the latest' }).click()
  await expect(section(page).getByText('Already the latest')).toBeVisible()

  await ask(page, uses(
    ['read_github', { number: 3 }],
    ['read_github', { number: 7, part: 'checks' }],
    ['write_file', { path: 'src/flag.js', text: 'export const colour = "blue"\n' }],
    ['open_pull_request', { title: 'Raise a flag', about: 'A blue flag.\n\nChecked by hand.' }],
  ))
  await expect(card(page).getByRole('heading')).toHaveText('Open a pull request?', { timeout: 15_000 })
  await expect(card(page).getByText('lino/boat, private')).toBeVisible()
  await expect(card(page).getByText('Checked by hand.')).toBeVisible()
  await card(page).getByRole('button', { name: /flag\.js/ }).click()
  await expect(card(page).locator('.diff .added')).toHaveText('+export const colour = "blue"\n')
  await card(page).getByRole('button', { name: 'Send to GitHub' }).click()

  const sent = answer(page).getByRole('region', { name: 'Sent to GitHub' })
  await expect(sent).toContainText('Pull request #9Raise a flag', { timeout: 15_000 })
  await answer(page).getByRole('button', { name: /Worked for/ }).click()
  const steps = answer(page).locator('.steps')
  await expect(steps.getByText('Read issue #3')).toBeVisible()
  await steps.getByRole('button', { name: 'Looked at the tests of pull request #7' }).click()
  await expect(steps.getByText('A taller mast: 2 test runs, 1 failed')).toBeVisible()
  await expect(steps.getByText('Opened pull request #9')).toBeVisible()
  await sent.getByRole('button', { name: 'Open on GitHub' }).click()
  await expect.poll(async () => JSON.stringify(await (await page.request.get(`${address}/api/shell/x`)).json())).toContain('https://github.com/lino/boat/pull/9')

  // the next change goes to the same pull request, and this time the person says no
  await ask(page, uses(['edit_file', { path: 'src/flag.js', old_text: 'blue', new_text: 'red' }], ['open_pull_request', { title: 'A red flag', about: '' }], ['comment_on_github', { number: 9, text: 'It is red now.' }]))
  await expect(card(page).getByRole('heading')).toHaveText('Add to pull request #9?', { timeout: 15_000 })
  await card(page).getByRole('button', { name: 'Don’t send' }).click()
  await expect(card(page).getByRole('heading')).toHaveText('Comment on pull request #9?')
  await card(page).getByRole('button', { name: 'Send to GitHub' }).click()
  await expect(answer(page).getByRole('region', { name: 'Sent to GitHub' })).toContainText('Comment on pull request #9', { timeout: 15_000 })

  await page.getByRole('button', { name: 'My boat', exact: true }).click()
  await expect(section(page).getByText('On pull request #9, Raise a flag')).toBeVisible()
  await expect(section(page).getByText('1 changed file not on GitHub yet')).toBeVisible()
  await section(page).getByRole('button', { name: 'Options for the repository' }).click()
  await section(page).getByRole('button', { name: 'Stop using it here' }).click()
  await expect(section(page).getByText('The folder of this project is a copy of lino/boat.')).toBeVisible()
  await section(page).getByRole('button', { name: 'Use it here' }).click()
  await expect(section(page).getByRole('button', { name: 'Get the latest' })).toBeVisible()
})
