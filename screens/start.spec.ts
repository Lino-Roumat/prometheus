import { readFileSync } from 'node:fs'
import { expect, test, type Page } from 'playwright/test'

// The page inside the app, as the app shows it: with files of its own, and nothing else to reach.
const HOME = 'https://appassets.androidplatform.net/start/'
const KINDS: Record<string, string> = { html: 'text/html', js: 'text/javascript', css: 'text/css', woff2: 'font/woff2' }

async function open(page: Page, at: string) {
  await page.route('**/*', (r) => {
    const { origin, pathname } = new URL(r.request().url())
    expect(origin + pathname).toContain(HOME)
    const name = pathname.slice('/start/'.length)
    return r.fulfill({ body: readFileSync(`android/app/src/main/assets/start/${name}`), contentType: KINDS[name.split('.').pop()!] })
  })
  await page.addInitScript(() => {
    const wishes: unknown[] = []
    Object.assign(globalThis, { wishes, prometheusApp: { postMessage: (words: string) => wishes.push(JSON.parse(words)) } })
  })
  await page.goto(`${HOME}start.html${at}`)
}
const wishes = (page: Page) => page.evaluate(() => (globalThis as unknown as { wishes: { do: string }[] }).wishes)

test.use({ viewport: { width: 412, height: 880 }, isMobile: true, hasTouch: true, colorScheme: 'dark', userAgent: 'Mozilla/5.0 PrometheusApp/1.7.0 (Pixel%208)' })

test('a new phone is told how to link a PC', async ({ page }) => {
  await open(page, '')
  await expect(page.getByRole('heading', { name: 'Link your PC' })).toBeVisible()
  await expect(page.getByRole('listitem')).toHaveCount(3)
  await page.getByRole('button', { name: 'Scan the code' }).tap()
  expect(await wishes(page)).toEqual([{ do: 'look', paper: '#141416', dark: true }, { do: 'scan' }])
  // no more to see than fits, on a small phone too
  await page.setViewportSize({ width: 360, height: 640 })
  await expect(page.getByRole('button', { name: 'Scan the code' })).toBeInViewport({ ratio: 1 })
})

test('it says why a code did not work', async ({ page }) => {
  await open(page, '#old')
  await expect(page.getByRole('alert')).toHaveText('This code was already used or is too old. Get a new one on your PC.')
  await open(page, '#unknown')
  await page.reload()
  await expect(page.getByRole('alert')).toContainText('it was removed there')
})

test('a PC that does not answer can be tried again', async ({ page }) => {
  await open(page, '#away')
  await expect(page.getByRole('heading', { name: 'Your PC can’t be reached' })).toBeVisible()
  await expect(page.getByText('Tailscale')).toHaveCount(0)
  await page.getByRole('button', { name: 'Try now' }).tap()
  await expect(page.getByRole('button', { name: 'Asking your PC…' })).toBeDisabled()
  await page.getByRole('button', { name: 'Scan the code' }).tap()
  expect((await wishes(page)).map((w) => w.do)).toEqual(['look', 'again', 'scan'])
})
