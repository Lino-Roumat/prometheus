import type { Page } from 'playwright/test'
import { back, menu, tellPc, test } from './phones'
import { answer, ask, box, expect } from './run'

const tour = (page: Page) => page.getByRole('dialog', { name: 'What’s new' })
const button = (page: Page, name: string) => tour(page).getByRole('button', { name, exact: true })
/** As if this version had just come over that one, or over one from before the tours. */
async function cameFrom(address: string, value: string | null) {
  // the first start notes its version a moment after the screen is there
  await expect.poll(async () => (await tellPc<{ settings: { toured?: string } }>(address, 'call', 'start', {})).settings.toured).toBeTruthy()
  await tellPc(address, 'call', 'set', { key: 'toured', value })
}

/** Goes to the end, and checks that each part of the app that a stop points at is really there. */
async function walk(page: Page, onPhone = false) {
  const card = tour(page).locator('.tour-card')
  for (let n = 1; ; n++) {
    await expect(card).toHaveAttribute('data-placed', 'true')
    const words = await tour(page).locator('.tour-words').innerText()
    expect(words).toContain(`${n} of `)
    const at = await card.getAttribute('data-at')
    // on a phone the menu is closed, so not every part can be pointed at
    if (at && !onPhone) {
      await expect(tour(page).locator('.tour-light'), `The part "${at}" of the tour is gone`).toBeInViewport()
      expect(await page.locator(`[data-tour='${at}']`).count()).toBe(1)
    } else if (!at) await expect(tour(page).locator('.tour-light')).toHaveCount(0)
    // the whole card, with Nano on top of it
    await expect(tour(page).locator('.tour-card > .nano')).toBeInViewport({ ratio: 1 })
    await expect(card).toBeInViewport({ ratio: 0.99 })
    if (!(await button(page, 'Next').count())) return n
    await expect(button(page, 'Next')).toBeFocused()
    await button(page, 'Next').press('Enter')
  }
}

test('after an update the tour begins by itself, once, and leads back', async ({ page, open }) => {
  const address = await open('ollama')
  await expect(tour(page)).toHaveCount(0)
  await ask(page, 'hello')
  await expect(answer(page)).toContainText(/\w/)
  await expect(page.getByRole('button', { name: 'Send', exact: true })).toBeVisible()
  await box(page).fill('half a thought')
  const title = await page.locator('.topbar-title').innerText()
  await cameFrom(address, '1.0.0')
  await tellPc(address, 'call', 'set', { key: 'back', value: { chat: (await tellPc<{ id: string }[]>(address, 'call', 'chats', {}))[0]!.id, words: {} } })
  await page.reload()

  await expect(tour(page)).toBeVisible()
  expect(await walk(page)).toBeGreaterThan(0)
  await button(page, 'Read more').click()
  expect(JSON.stringify(await (await page.request.get(`${address}/api/shell/open_link`)).json())).toMatch(/releases\/tag\/v\d+\.\d+\.\d+"/)
  await button(page, 'Done').click()
  await expect(tour(page)).toHaveCount(0)
  await expect(page.locator('.topbar-title')).toHaveText(title)
  await expect(answer(page)).toContainText(/\w/)

  await page.reload()
  await expect(box(page)).toBeVisible()
  await expect(tour(page)).toHaveCount(0)
})

test('someone from a version before the tours sees them too, and can skip', async ({ page, open }) => {
  const address = await open('ollama')
  await tellPc(address, 'call', 'save_project', { name: 'Video game', instructions: '' })
  await cameFrom(address, null)
  await page.reload()
  await expect(tour(page)).toContainText('New in version')
  await page.keyboard.press('Escape')
  await expect(tour(page)).toHaveCount(0)
  await expect(page.getByRole('heading', { name: 'What are we' })).toBeVisible()
})

test('the tour can be taken again from Settings, in a small window too', async ({ page, open }) => {
  await open('ollama')
  await page.setViewportSize({ width: 860, height: 560 })
  await page.getByRole('button', { name: 'Settings', exact: true }).click()
  await page.getByRole('button', { name: 'Take the tour' }).click()
  await walk(page)
  await page.setViewportSize({ width: 1440, height: 900 })
  await button(page, 'Back').click()
  await expect(button(page, 'Next')).toBeVisible()
  await button(page, 'Skip').click()
  await expect(page.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible()
})

test('a phone has it in Settings, and its back button leaves it', async ({ add }) => {
  const { phone } = await add('ollama')
  await menu(phone, 'Settings')
  const take = phone.getByRole('button', { name: 'Take the tour' })
  await take.tap()
  await walk(phone, true)
  await button(phone, 'Done').tap()
  await expect(tour(phone)).toHaveCount(0)
  await take.tap()
  await button(phone, 'Next').tap()
  await back(phone)
  await expect(tour(phone)).toHaveCount(0)
  await expect(take).toBeVisible()
})
