import { ask, answer, box, test, expect } from './run'
import type { Page } from 'playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const about = (page: Page) => page.getByRole('region', { name: 'About' })
const restart = 'Restart to update'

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
  await page.route('**/api/shell/update', (route) => route.fulfill({ json: { state: 'trouble', problem: { code: 'update_network' }, went: null } }))
  await open('ollama')
  await button(page, 'Settings').click()
  await expect(about(page)).toContainText('Could not reach GitHub.')
  await expect(button(page, 'Check for updates')).toBeEnabled()
})

test('after the restart the person is where they were', async ({ page, open }) => {
  let went: object | null = null
  await page.route('**/api/shell/update', (route) => route.fulfill({ json: { state: went ? 'idle' : 'ready', version: '99.0.0', went } }))
  // the app is gone before it could answer
  await page.route('**/api/shell/install_update', () => {})
  const address = await open('ollama')
  await box(page).fill('for another chat')
  await button(page, 'New chat').click()
  await ask(page, 'hello')
  await expect(answer(page)).toContainText(/\w/)
  await expect(button(page, 'Send')).toBeVisible()
  const title = await page.locator('.topbar-title').innerText()
  await box(page).fill('half a thought')
  await button(page, restart).click()
  await expect(button(page, 'Restarting…')).toBeDisabled()

  went = { version: '99.0.0', well: true }
  await page.reload()
  await expect(page.locator('.topbar-title')).toHaveText(title)
  await expect(box(page)).toHaveValue('half a thought')
  await expect(button(page, restart)).toHaveCount(0)
  const news = page.getByRole('status').filter({ hasText: 'Prometheus is now version 99.0.0.' })
  await expect(news).toBeVisible()
  await news.getByRole('button', { name: 'What’s new' }).click()
  await expect(news).toHaveCount(0)
  const log = await (await page.request.get(`${address}/api/shell/open_link`)).json()
  expect(JSON.stringify(log)).toContain('https://github.com/Lino-Roumat/prometheus/releases/tag/v99.0.0')

  // only the first start after the update goes back
  went = { version: '99.0.0', well: false }
  await page.reload()
  await expect(page.getByRole('status').filter({ hasText: 'could not be installed' })).toBeVisible()
  await expect(page.locator('.topbar-title')).toHaveText('')
})
