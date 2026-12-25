import type { Page } from 'playwright/test'
import { box, expect, menu, say, tellPc, test } from './phones'
import { answer, box as boxOnPc } from './run'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const about = (phone: Page) => phone.getByRole('region', { name: 'About' })
const waiting = (phone: Page) => phone.getByRole('group', { name: 'Prometheus updates' })
const updating = (phone: Page) => phone.getByRole('heading', { name: 'Updating Prometheus' })
const unreachable = (phone: Page) => phone.getByRole('heading', { name: 'Your PC can’t be reached' })
/** What the PC tells the phone once Prometheus is open again. */
const answers = (phone: Page, pc: string, news: object) =>
  phone.route('**/api/call/start', async (route) => route.fulfill({ json: { ...await tellPc<object>(pc, 'call', 'start', {}), ...news } }))

test('the phone gets a new version for the PC, and starts it there', async ({ page: pc, add }) => {
  const { phone } = await add('ollama,update')
  await boxOnPc(pc).fill('half a thought on the PC')
  await menu(phone, 'Settings')
  await expect(about(phone).getByRole('switch', { name: 'Update by itself' })).toBeChecked()
  await button(phone, 'Check for updates').tap()
  await expect(about(phone)).toContainText('Getting version 99.0.0 · 40%')
  await expect(about(phone)).toContainText('Version 99.0.0 is ready. Prometheus restarts on your PC')
  // the PC hears it too, and so does the page of the phone where a chat starts
  await expect(button(pc, 'Restart to update')).toBeVisible()
  await menu(phone, 'New chat')
  await expect(waiting(phone)).toContainText('Version 99.0.0 is ready')

  // the PC notes what is open there before it closes
  const noted = pc.waitForRequest((r) => r.url().endsWith('/api/call/set') && !!r.postData()?.includes('half a thought on the PC'))
  await waiting(phone).getByRole('button', { name: 'Update now' }).tap()
  await noted
  // the installer here can't start: the phone says so, and both go on as before
  await expect(phone.getByRole('alert')).toContainText('Windows could not start the installer')
  await expect(updating(phone)).toHaveCount(0)
  await expect(waiting(phone).getByRole('button')).toBeEnabled()
  await expect(button(pc, 'Restart to update')).toBeEnabled()
  await expect(boxOnPc(pc)).toHaveValue('half a thought on the PC')
})

test('the phone waits while the PC restarts, and is where it was', async ({ add }) => {
  const { phone, road, pc } = await add('strata,update')
  await say(phone, 'Use: change_in_prometheus {"what":"update","to":"newest"}')
  const did = answer(phone).getByRole('region', { name: 'What was done in Prometheus' })
  await expect(did).toContainText('Got version 99.0.0')
  await box(phone).fill('half a thought')
  // the PC says yes, and is gone
  await phone.route('**/api/call/install_update', (route) => route.fulfill({ json: null }))
  await did.getByRole('button', { name: 'Update now' }).tap()
  await expect(updating(phone)).toBeVisible()
  road.cut()
  // that it can't be reached is no trouble now
  await phone.waitForTimeout(5000)
  await expect(updating(phone)).toBeVisible()
  await expect(unreachable(phone)).toHaveCount(0)

  // a new version answers, and somebody at the PC has read already that it is there
  await answers(phone, pc, { version: '99.0.0', update: { state: 'idle', went: null } })
  road.mend()
  await expect(phone.getByRole('status').filter({ hasText: 'Prometheus is now version 99.0.0.' })).toBeVisible({ timeout: 15_000 })
  await expect(updating(phone)).toHaveCount(0)
  await expect(box(phone)).toHaveValue('half a thought')
  await expect(did).toContainText('Got version 99.0.0')
  await expect(did.getByRole('button')).toHaveCount(0)
  // nothing of it stays behind on the phone
  expect(await phone.evaluate(() => sessionStorage.getItem('back'))).toBe('null')
})

test('a version that did not go in is said on the phone', async ({ add }) => {
  const { phone, road, pc } = await add('strata,update')
  await tellPc(pc, 'call', 'check_update', {})
  await phone.route('**/api/call/install_update', (route) => route.fulfill({ json: null }))
  await waiting(phone).getByRole('button', { name: 'Update now' }).tap()
  await expect(updating(phone)).toBeVisible()
  road.cut()
  await answers(phone, pc, { update: { state: 'ready', version: '99.0.0', went: { version: '99.0.0', well: false } } })
  road.mend()
  await expect(phone.getByRole('status').filter({ hasText: 'Version 99.0.0 could not be installed. Nothing was lost. Choose “Update now” to try again.' })).toBeVisible({ timeout: 15_000 })
  await expect(waiting(phone).getByRole('button')).toBeEnabled()
})
