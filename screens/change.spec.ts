import type { Page } from 'playwright/test'
import { GAME, STORY, swap } from './made'
import { answer, ask, box, expect, test } from './run'

const panel = (page: Page) => page.getByRole('complementary', { name: 'Side panel' })
const inside = (page: Page) => panel(page).frameLocator('iframe')
const button = (page: Page, name: string) => panel(page).getByRole('button', { name, exact: true })
const words = (page: Page) => panel(page).getByRole('textbox', { name: 'What should change' })
async function make(page: Page, text: string) {
  const answers = page.getByRole('article')
  const before = await answers.count()
  await ask(page, `Write this:\n${text}`)
  await expect(answers).toHaveCount(before + 1)
  await expect(answers.last().getByRole('button', { name: 'Copy answer' })).toBeVisible({ timeout: 15_000 })
}

test('a change makes a new version of all of it', async ({ page, open }) => {
  await open('strata')
  await make(page, GAME)
  await expect(inside(page).getByRole('button', { name: 'Climb' })).toBeVisible()
  await inside(page).getByRole('button', { name: 'Climb' }).click()
  await expect(inside(page).getByText('Steps: 1')).toBeVisible()
  await make(page, `Done:\n\n${swap('The Lighthouse', ['<button id="climb">Climb</button>', '<button id="climb">Go up</button>'])}\n\nAnything else?`)
  await expect(panel(page)).toContainText('2 of 2')
  await expect(inside(page).getByRole('button', { name: 'Go up' })).toBeVisible()
  // it goes on where it was
  await expect(inside(page).getByText('Steps: 1')).toBeVisible()
  await expect(answer(page).getByRole('button', { name: 'The Lighthouse App, version 2 of 2' })).toBeVisible()
  await expect(answer(page)).not.toContainText('SEARCH')

  // one that has no clear place changes nothing, and says so
  await make(page, swap('The Lighthouse', ['<button id="climb">Jump</button>', '<button>Fly</button>']))
  await expect(answer(page).getByRole('button', { name: 'The Lighthouse App, the change didn’t fit' })).toBeVisible()
  await expect(panel(page)).toContainText('The change didn’t fit, so nothing was changed.')
  await expect(inside(page).getByRole('button', { name: 'Go up' })).toBeVisible()
  await button(page, 'Write all of it again').click()
  await expect(page.locator('.bubble').last()).toContainText('Write all of “The Lighthouse” again')

  // the page of all creations has it once, with its versions
  await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Creations' }).click()
  await expect(page.getByRole('listitem')).toHaveText([/^The Lighthouse.*App, 2 versions/])
})

test('while a change is written, the creation stays as it is', async ({ page, open }) => {
  await open('strata')
  await make(page, GAME)
  await ask(page, `Write this:\n${swap('The Lighthouse', ['<h1>The Lighthouse</h1>', `<h1>The Last Light</h1>${'\n<p>Another line of the story.</p>'.repeat(150)}`])}`)
  await expect(answer(page).getByRole('button', { name: 'The Lighthouse App, being changed' })).toBeVisible()
  await expect(panel(page)).toContainText('It is being changed.')
  await expect(inside(page).getByRole('heading', { name: 'The Lighthouse' })).toBeVisible()
  await expect(button(page, 'Change something in it')).toHaveCount(0)
  await button(page, 'Stop').click()
  await expect(answer(page).getByRole('button', { name: 'The Lighthouse App, the change was not finished' })).toBeVisible()
  await expect(inside(page).getByRole('heading', { name: 'The Lighthouse' })).toBeVisible()
})

test('the person points at what should change', async ({ page, open }) => {
  await open('strata')
  await make(page, GAME)
  await button(page, 'Change something in it').click()
  await expect(words(page)).toBeFocused()
  await inside(page).getByRole('button', { name: 'Climb' }).click()
  // it doesn't do what it usually does
  await expect(inside(page).getByText('Steps: 0')).toBeVisible()
  await expect(panel(page).locator('.chip')).toHaveText(['The button “Climb”'])
  await inside(page).getByRole('heading').click()
  await expect(panel(page).locator('.chip')).toHaveText(['The title “The Lighthouse”'])
  // a button that is turned off can be pointed at too
  await inside(page).getByRole('button', { name: 'Rest' }).click({ modifiers: ['Control'], force: true })
  await inside(page).locator('canvas').click({ modifiers: ['Control'], position: { x: 30, y: 20 } })
  await expect(panel(page).locator('.chip')).toHaveText(['The title “The Lighthouse”', 'The button “Rest”', /^A place in the picture, 60 from the left and 40 from the top/])
  await page.screenshot({ path: process.env.SHOTS ? `${process.env.SHOTS}/point.png` : undefined })
  await panel(page).getByRole('button', { name: /^Leave out: A place/ }).click()
  await panel(page).getByRole('button', { name: 'Leave out: The title “The Lighthouse”' }).click()
  await expect(panel(page).locator('.chip')).toHaveText(['The button “Rest”'])
  await expect(words(page)).toBeFocused()
  await words(page).fill('Make it green')
  await words(page).press('Enter')

  const question = page.locator('.question').last()
  await expect(question.locator('.bubble')).toHaveText('Make it green')
  await expect(question.locator('.chip')).toHaveText(['The button “Rest” in “The Lighthouse”'])
  await expect(question.locator('.chip')).toHaveAttribute('title', '<button id="rest" disabled>Rest</button>')
  await expect(words(page)).toHaveCount(0)
  await expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeVisible()
  // the page works again as it did
  await inside(page).getByRole('button', { name: 'Climb' }).click()
  await expect(inside(page).getByText('Steps: 1')).toBeVisible()

  // editing the question keeps what was pointed at
  await question.hover()
  await question.getByRole('button', { name: 'Edit question', exact: true }).click()
  await expect(question.getByRole('textbox')).toHaveValue('Make it green')
  await question.getByRole('textbox').press('Escape')
  await expect(question.getByRole('textbox')).toHaveCount(0)
  await question.hover()
  await question.getByRole('button', { name: 'Edit question', exact: true }).click()
  await question.getByRole('textbox').fill('Make it blue')
  await question.getByRole('textbox').press('Enter')
  await expect(question.locator('.bubble')).toHaveText('Make it blue')
  await expect(question.locator('.chip')).toHaveText(['The button “Rest” in “The Lighthouse”'])
})

test('a change from the large view, without the chat', async ({ page, open }) => {
  await open('strata')
  await make(page, GAME)
  await button(page, 'Fill the window').click()
  await expect(box(page)).toBeHidden()
  await button(page, 'Change something in it').click()
  await words(page).fill(`Write this:\n${swap('The Lighthouse', ['<h1>The Lighthouse</h1>', '<h1>The Last Light</h1>'])}`)
  await words(page).press('Enter')
  await expect(inside(page).getByRole('heading', { name: 'The Last Light' })).toBeVisible()
  await expect(panel(page)).toContainText('2 of 2')
  await expect(box(page)).toBeHidden()

  // Escape ends it, also while the page is in use
  await button(page, 'Change something in it').click()
  await words(page).press('Escape')
  await expect(words(page)).toHaveCount(0)

  // when it only got words back, it says where they are
  await button(page, 'Change something in it').click()
  await words(page).fill('Write this: Which colour?')
  await button(page, 'Change it').click()
  await expect(panel(page)).toContainText('Nothing was changed. The answer is in the chat.')
  await page.screenshot({ path: process.env.SHOTS ? `${process.env.SHOTS}/inchat.png` : undefined })
  await button(page, 'Show the chat').last().click()
  await expect(answer(page)).toContainText('Which colour?')
})

test('words in a document are pointed at by selecting them', async ({ page, open }) => {
  await open('strata')
  await make(page, STORY)
  await panel(page).getByText('Ada finds a map').selectText()
  await button(page, 'Change something in it').click()
  await expect(panel(page).locator('.chip')).toHaveText(['The words “Ada finds a map in the old lighthouse.”'])
  await panel(page).getByRole('listitem').filter({ hasText: 'The keeper' }).selectText()
  await expect(panel(page).locator('.chip')).toHaveText(['The words “The keeper, who never sleeps.”'])
  await page.screenshot({ path: process.env.SHOTS ? `${process.env.SHOTS}/document.png` : undefined })
  await words(page).fill('Say more')
  await words(page).press('Enter')
  await expect(page.locator('.question').last().locator('.chip')).toHaveText(['The words “The keeper, who never sleeps.” in “The story”'])
  await expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeVisible()
  await make(page, swap('The story', ['Ada finds a map in the old lighthouse.', 'Mara finds a map.'], 'markdown'))
  await expect(panel(page)).toContainText('Mara finds a map.')
  await expect(panel(page)).toContainText('2 of 2')
})
