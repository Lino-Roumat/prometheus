// The seal of a page is stricter on a phone, see phone/src/seal.rs, and what a page counts on has to work in it too.

import type { Page } from 'playwright/test'
import { DIAGRAM, GAME, HABITS, PAGES, swap } from './made'
import { back, expect, menu, say, test } from './phones'

const button = (phone: Page, name: string) => phone.getByRole('button', { name, exact: true })
const inside = (phone: Page) => phone.frameLocator('iframe')
async function make(phone: Page, text: string) {
  const answers = phone.getByRole('article')
  const before = await answers.count()
  await say(phone, `Write this:\n${text}`)
  await expect(answers).toHaveCount(before + 1)
  await expect(answers.last().getByRole('button', { name: 'Copy answer' })).toBeVisible({ timeout: 15_000 })
}

const names = Object.keys(PAGES)
for (const half of [0, 1]) {
  test(`what a page counts on is there on a phone too, part ${half + 1}`, async ({ add }) => {
    test.setTimeout(60_000)
    const { phone } = await add('strata')
    for (const name of names.filter((_, n) => n % 2 === half)) {
      await make(phone, PAGES[name]!.replace('<title>Test', `<title>${name}`))
      await phone.getByRole('article').last().getByRole('button', { name: `${name} App` }).tap()
      await expect(inside(phone).locator('#out'), name).toHaveText('works', { timeout: 10_000 })
      await expect(phone.getByText('doesn’t work')).toHaveCount(0)
      await back(phone)
    }
  })
}

test('a creation goes on from the PC to the phone', async ({ page: pc, add }) => {
  const { phone } = await add('strata')
  await make(phone, HABITS)
  await phone.getByRole('article').last().getByRole('button', { name: 'Habit tracker' }).tap()
  const saved = phone.waitForResponse((r) => r.request().postData()?.includes('{"days":"1"}') ?? false)
  await inside(phone).getByRole('button', { name: 'Done today' }).tap()
  await expect(inside(phone).getByText('1 days')).toBeVisible()
  await saved

  await pc.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Creations' }).click()
  await pc.getByRole('button', { name: 'Habit tracker', exact: true }).click()
  await inside(pc).getByRole('button', { name: 'Done today' }).click()
  await expect(inside(pc).getByText('2 days')).toBeVisible()

  await back(phone)
  await make(phone, DIAGRAM)
  await back(phone)
  await menu(phone, 'Creations')
  await expect(phone.getByRole('listitem')).toHaveText([/^Flowchart/, /^Habit tracker/])
  await button(phone, 'Habit tracker').tap()
  await expect(inside(phone).getByText('2 days')).toBeVisible()
  await back(phone)
  await expect(phone.getByRole('listitem')).toHaveCount(2)
  await button(phone, 'Flowchart').tap()
  await expect(inside(phone).locator('svg .node')).toHaveCount(4)
})

test('a creation is changed on the phone by pointing at it', async ({ add }) => {
  const { phone } = await add('strata')
  await make(phone, GAME)
  await phone.getByRole('article').last().getByRole('button', { name: 'The Lighthouse' }).tap()
  await button(phone, 'Change something in it').tap()
  await inside(phone).getByRole('button', { name: 'Climb' }).tap()
  await expect(phone.locator('.change-bar .chip')).toHaveText(['The button “Climb”'])
  await expect(inside(phone).getByText('Steps: 0')).toBeVisible()
  await phone.screenshot({ path: process.env.SHOTS ? `${process.env.SHOTS}/phone.png` : undefined })
  await phone.getByRole('textbox', { name: 'What should change' }).fill(`Write this:\n${swap('The Lighthouse', ['<button id="climb">Climb</button>', '<button id="climb">Go up</button>'])}`)
  await button(phone, 'Change it').tap()
  await expect(inside(phone).getByRole('button', { name: 'Go up' })).toBeVisible()
  await inside(phone).getByRole('button', { name: 'Go up' }).tap()
  await expect(inside(phone).getByText('Steps: 1')).toBeVisible()
  await phone.screenshot({ path: process.env.SHOTS ? `${process.env.SHOTS}/phone2.png` : undefined })

  await button(phone, 'Change something in it').tap()
  await phone.getByRole('textbox', { name: 'What should change' }).fill('Write this: Which colour?')
  await button(phone, 'Change it').tap()
  await expect(phone.getByText('Nothing was changed. The answer is in the chat.')).toBeVisible()
  await button(phone, 'Show the chat').tap()
  await expect(phone.getByRole('article').last()).toContainText('Which colour?')
})
