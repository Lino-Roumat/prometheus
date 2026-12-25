import { ask, answer, box, test, expect } from './run'
import type { Page } from 'playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const about = (page: Page) => page.getByRole('region', { name: 'About' })
const restart = 'Restart to update'
/** What the screen reads at its start says this about new versions. */
const saysAtStart = (page: Page, update: () => object) => page.route('**/api/call/start', async (route) => {
  const response = await route.fetch()
  await route.fulfill({ response, json: { ...await response.json(), update: update() } })
})

test('a new version is fetched, and one button restarts into it', async ({ page, open }) => {
  await open('ollama,update')
  await expect(button(page, restart)).toHaveCount(0)
  await button(page, 'Settings').click()
  await expect(about(page)).toContainText('New versions come by themselves.')
  await button(page, 'Check for updates').click()
  await expect(about(page)).toContainText('Getting version 99.0.0 · 40%')
  await expect(about(page)).toContainText('Version 99.0.0 is ready')
  // in Settings, and on every page beside the buttons of the window
  await expect(button(page, restart)).toHaveCount(2)
  await button(page, 'New chat').click()
  // the installer here can't start: it is said, and nothing else changes
  await button(page, restart).click()
  await expect(page.getByRole('alert')).toContainText('Windows could not start the installer')
  await expect(button(page, restart)).toBeEnabled()
})

test('a model that is asked gets it, and leaves the restart to the person', async ({ page, open }) => {
  await open('strata,update')
  await ask(page, 'Use: change_in_prometheus {"what":"update","to":"newest"}')
  const did = answer(page).getByRole('region', { name: 'What was done in Prometheus' })
  await expect(did).toContainText('Got version 99.0.0')
  await expect(did.getByRole('button')).toHaveText([restart])
  await did.getByRole('button').click()
  await expect(page.getByRole('alert')).toContainText('Windows could not start the installer')
})

test('there may be nothing new, and the person can turn updates off', async ({ page, open }) => {
  await open('ollama')
  await button(page, 'Settings').click()
  await button(page, 'Check for updates').click()
  await expect(about(page)).toContainText('This is the newest version.')
  const itself = page.getByRole('switch', { name: 'Update by itself' })
  await expect(itself).toBeChecked()
  await itself.click()
  await page.reload()
  await button(page, 'Settings').click()
  await expect(itself).not.toBeChecked()
})

test('trouble is told to someone who asked', async ({ page, open }) => {
  await saysAtStart(page, () => ({ state: 'trouble', problem: { code: 'update_network' }, went: null }))
  await open('ollama')
  await button(page, 'Settings').click()
  await expect(about(page)).toContainText('Could not reach GitHub.')
  await expect(button(page, 'Check for updates')).toBeEnabled()
})

test('after the restart the person is where they were', async ({ page, open }) => {
  let went: object | null = null
  await saysAtStart(page, () => ({ state: went ? 'idle' : 'ready', version: '99.0.0', went }))
  // the app is gone before it could answer
  await page.route('**/api/call/install_update', () => {})
  await open('ollama')
  await box(page).fill('for another chat')
  await button(page, 'New chat').click()
  await ask(page, 'hello')
  await expect(answer(page)).toContainText(/\w/)
  await expect(button(page, 'Send')).toBeVisible()
  await box(page).fill('half a thought')
  // a split screen comes back too, with the same one in use
  await button(page, 'New chat').click()
  await ask(page, 'and hello')
  await expect(answer(page)).toContainText('and hello')
  await expect(button(page, 'Send')).toBeVisible()
  await button(page, 'Split screen').click()
  await page.locator('.split-menu').getByRole('button').click()
  const [left, right] = [page.locator('.pane').nth(0), page.locator('.pane').nth(1)]
  await box(page).first().fill('and another')
  await button(page, restart).click()
  await expect(button(page, 'Restarting…')).toBeDisabled()

  went = { version: '99.0.0', well: true }
  await page.reload()
  await expect(left.getByRole('article')).toContainText('and hello')
  await expect(left.getByRole('textbox')).toHaveValue('and another')
  await expect(right.getByRole('textbox')).toHaveValue('half a thought')
  await expect(left).toHaveAttribute('data-in-use', 'true')
  await expect(button(page, restart)).toHaveCount(0)
  const news = page.getByRole('status').filter({ hasText: 'Prometheus is now version 99.0.0.' })
  await expect(news).toBeVisible()
  await news.getByRole('button', { name: 'What’s new' }).click()
  await expect(news).toHaveCount(0)
  await expect(page.getByRole('dialog', { name: 'What’s new' })).toBeVisible()
  await page.keyboard.press('Escape')

  // only the first start after the update goes back
  went = { version: '99.0.0', well: false }
  await page.reload()
  await expect(page.getByRole('status').filter({ hasText: 'could not be installed' })).toBeVisible()
  await expect(page.locator('.topbar-title')).toHaveText('')
})
