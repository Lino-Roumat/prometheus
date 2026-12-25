// Questions the person answers with a click, and quizzes.

import { answer, ask, box, expect, test } from './run'
import type { Locator, Page } from 'playwright/test'
import { back, expect as see, menu, say, test as onPhones } from './phones'

export const TRIP = `Use: ask_person ${JSON.stringify({ questions: [
  { question: 'Who is coming along?', choices: [{ name: 'Just me' }, { name: 'Two of us' }, { name: 'A family with children' }] },
  { question: 'What should the trip be about?', several: true, choices: [{ name: 'Food and markets' }, { name: 'Museums and old streets' }, { name: 'Nature and walking' }] },
  { question: 'How full should the days be?', suggest: 'Balanced', choices: [{ name: 'Calm', about: 'One thing a day, and time to wander' }, { name: 'Balanced', about: 'Two or three things, with a long lunch' }] },
] })}`
const CHINA = `Use: give_quiz ${JSON.stringify({ title: 'China', questions: [
  { question: 'Which dynasty built most of the Great Wall that stands today?', choices: ['Han', 'Tang', 'Ming', 'Qing'], right: 'Ming', why: 'The Ming rebuilt it in brick and stone from the 14th century on.' },
  { question: 'What is the longest river in China?', choices: ['Yellow River', 'Yangtze', 'Pearl River', 'Mekong'], right: 'Yangtze', why: 'It is about 6,300 km long.' },
  { question: 'Is the cat in the Chinese zodiac?', choices: ['Yes', 'No'], right: 'No', why: 'The story says it overslept and missed the race.' },
] })}`

const card = (page: Page) => answer(page).getByRole('region', { name: 'Has a question for you' })
const said = (page: Page | Locator) => page.getByLabel('Your answers')
const quiz = (page: Page) => page.getByRole('region', { name: 'Quiz' })
/** A card takes no clicks in its first moment, and Playwright waits for that. */
const choose = (where: Locator, name: string | RegExp) => where.getByRole('button', { name }).click()

test('it asks one question at a time, and goes on with the answers in a new answer', async ({ page, open }) => {
  await open('strata')
  await ask(page, TRIP)
  await expect(card(page).getByRole('heading')).toHaveText('Who is coming along?')
  await expect(card(page)).toContainText('1 of 3')
  await expect(answer(page).getByRole('status').first()).toContainText('Has a question for you')
  await expect(card(page).getByRole('button', { name: 'Back' })).toHaveCount(0)
  await choose(card(page), 'Just me')

  // back to the one before, to say something else
  await expect(card(page)).toContainText('2 of 3')
  await choose(card(page), 'Back')
  await expect(card(page).getByRole('heading')).toHaveText('Who is coming along?')
  await choose(card(page), 'Two of us')

  // as many as they like, with something of their own
  await expect(card(page)).toContainText('Choose as many as you like.')
  await expect(card(page).getByRole('button', { name: 'Next' })).toBeDisabled()
  await choose(card(page), 'Food and markets')
  await choose(card(page), 'Nature and walking')
  await choose(card(page), 'Food and markets')
  await expect(card(page).getByRole('button', { name: 'Nature and walking' })).toHaveAttribute('aria-pressed', 'true')
  await expect(card(page).getByRole('button', { name: 'Food and markets' })).toHaveAttribute('aria-pressed', 'false')
  await choose(card(page), 'Something else')
  await card(page).getByRole('textbox', { name: 'Your own answer' }).fill('old boats')
  await choose(card(page), 'Next')

  // it stays while the person looks at another chat
  await expect(card(page).getByRole('button', { name: /^Balanced/ })).toContainText('Suggested')
  const side = page.getByRole('navigation', { name: 'Main' })
  await side.getByRole('button', { name: 'New chat' }).click()
  await side.locator('.chat-row').first().getByRole('button').first().click()
  await expect(card(page).getByRole('heading')).toHaveText('How full should the days be?')
  await choose(card(page), 'You decide')

  // what they said is the end of that answer, and the next one is Prometheus's
  const [first, next] = [page.getByRole('article').first(), page.getByRole('article').nth(1)]
  await expect(next).toContainText('I found: The person answered')
  await expect(next.getByRole('button', { name: 'Copy answer' })).toBeAttached()
  await expect(card(page)).toHaveCount(0)
  await expect(said(next)).toHaveCount(0)
  await expect(first).toContainText(/Let me look\..*Who is coming along\?/)
  await expect(page.locator('.question')).toHaveCount(1)
  await expect(said(page).locator('dt')).toHaveText(['Who is coming along?', 'What should the trip be about?', 'How full should the days be?'])
  await expect(said(page).locator('dd')).toHaveText(['Two of us', 'Nature and walking, old boats', 'Left to Prometheus'])
  await first.getByRole('button', { name: /^Worked for/ }).click()
  await expect(first).toContainText('Asked you 3 questions')
})

test('what is typed in the message box is the answer too, and Stop ends the questions', async ({ page, open }) => {
  await open('strata')
  await ask(page, TRIP)
  await expect(box(page)).toHaveAttribute('placeholder', 'Or answer in your own words')
  await box(page).fill('My two cats and me')
  await box(page).press('Enter')
  await expect(card(page).getByRole('heading')).toHaveText('What should the trip be about?')
  await expect(box(page)).toHaveValue('')
  await page.getByRole('button', { name: 'Stop', exact: true }).click()
  await expect(answer(page).getByRole('status').first()).toContainText('Stopped')
  await expect(card(page)).toHaveCount(0)
  await expect(said(page).locator('dd')).toHaveText(['My two cats and me'])
})

/** Answers the question on the screen, right or wrong, whatever the order of the choices is. */
async function guess(page: Page, right: string, well: boolean) {
  const choices = quiz(page).getByRole('group').getByRole('button')
  await (well ? choices.filter({ hasText: right }) : choices.filter({ hasNotText: right }).first()).click()
  await expect(quiz(page).getByRole('status')).toContainText(well ? 'Right.' : 'Not quite.')
  await expect(choices.filter({ hasText: right })).toHaveAttribute('data-went', 'right')
  await expect(choices.first()).toBeDisabled()
}

test('a quiz says at once what was right, and how it went at the end', async ({ page, open }) => {
  await open('strata')
  await ask(page, CHINA)
  await expect(quiz(page)).toContainText('Question 1 of 3')
  await guess(page, 'Ming', true)
  await expect(quiz(page)).toContainText('in brick and stone')
  // the keyboard goes on to the next one
  await expect(quiz(page).getByRole('button', { name: 'Next' })).toBeFocused()
  await page.keyboard.press('Enter')
  await guess(page, 'Yangtze', false)
  await choose(quiz(page), 'Next')

  // the place is kept, also when the page is opened again
  await expect(quiz(page).getByRole('heading')).toHaveText('Is the cat in the Chinese zodiac?')
  await page.reload()
  await page.getByRole('navigation', { name: 'Main' }).locator('.chat-row').first().getByRole('button').first().click()
  await expect(quiz(page)).toContainText('Question 3 of 3')
  await guess(page, 'No', true)
  await choose(quiz(page), 'See how you did')
  await expect(quiz(page).getByRole('heading')).toHaveText('2 of 3 right')
  await choose(quiz(page), /longest river/)
  await expect(quiz(page).getByRole('listitem').nth(1)).toContainText(/Yangtze.*You chose/)

  await choose(quiz(page), 'Explain what I missed')
  await expect(page.locator('.question').last()).toContainText('Explain the questions I got wrong.')
  await expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeAttached()
  // the first one is still there to read, and only the last answer offers to go on
  await expect(quiz(page).getByRole('heading')).toHaveText('2 of 3 right')
  await expect(quiz(page).getByRole('button', { name: 'More questions' })).toHaveCount(0)
})

onPhones('questions and quizzes on the phone, in step with the PC', async ({ page: pc, add }) => {
  const { phone } = await add('strata')
  await say(phone, TRIP)
  await see(card(phone)).toBeVisible()
  see((await card(phone).boundingBox())!.width).toBeLessThanOrEqual(412)
  for (const b of await card(phone).getByRole('button').all()) see((await b.boundingBox())!.height).toBeGreaterThanOrEqual(43)
  await card(phone).getByRole('button', { name: 'Two of us' }).tap()
  await see(card(phone)).toContainText('2 of 3')

  // the PC is where the phone is, and the other way round
  await pc.getByRole('navigation', { name: 'Main' }).locator('.chat-row').first().getByRole('button').first().click()
  await see(card(pc)).toContainText('2 of 3')
  await choose(card(pc), 'You decide')
  await see(card(phone)).toContainText('3 of 3')
  await card(phone).getByRole('button', { name: /^Calm/ }).tap()
  for (const screen of [phone, pc]) await see(said(screen).locator('dd')).toHaveText(['Two of us', 'Left to Prometheus', 'Calm'])

  await back(phone)
  await menu(phone, 'New chat')
  await say(phone, CHINA)
  await see(quiz(phone)).toContainText('Question 1 of 3')
  for (const b of await quiz(phone).getByRole('button').all()) see((await b.boundingBox())!.height).toBeGreaterThanOrEqual(43)
  await guess(phone, 'Ming', true)
  await quiz(phone).getByRole('button', { name: 'Next' }).tap()
  await see(quiz(phone)).toContainText('Question 2 of 3')
})
