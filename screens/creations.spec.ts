import type { Page } from 'playwright/test'
import { BROKEN, BROKEN_DIAGRAM, DIAGRAM, HABITS, PAGES, REPAIRED } from './made'
import { answer, ask, box, expect, test } from './run'

const panel = (page: Page) => page.getByRole('complementary', { name: 'Side panel' })
const inside = (page: Page) => panel(page).frameLocator('iframe')
/** Asks for it in the chat that is open, and waits until it is written. */
async function make(page: Page, text: string) {
  const answers = page.getByRole('article')
  const before = await answers.count()
  await ask(page, `Write this:\n${text}`)
  await expect(answers).toHaveCount(before + 1)
  await expect(answers.last().getByRole('button', { name: 'Copy answer' })).toBeVisible({ timeout: 15_000 })
}
const toPage = (page: Page) => page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Creations' }).click()

for (const [name, text] of Object.entries(PAGES)) {
  test(`what a page counts on is there without internet: ${name}`, async ({ page, open }) => {
    await open('strata')
    await make(page, text)
    await expect(inside(page).locator('#out')).toHaveText('works', { timeout: 10_000 })
    await expect(panel(page)).not.toContainText('doesn’t work')
    await expect(panel(page)).not.toContainText('blocked here')
  })
}

test('a component alone runs, and remembers what was done in it', async ({ page, open }) => {
  await open('strata')
  await make(page, HABITS)
  await inside(page).getByRole('button', { name: 'Done today' }).click()
  await inside(page).getByRole('button', { name: 'Done today' }).click()
  await expect(inside(page).getByText('2 days')).toBeVisible()
  await expect(inside(page).locator('.recharts-bar-rectangle')).toHaveCount(2)
  await expect(inside(page).getByRole('button')).toHaveCSS('color', 'rgb(255, 255, 255)')
  await expect(panel(page)).toContainText('What you do in it is kept on your PC.')

  // closed and opened again, also from another page
  await panel(page).getByRole('button', { name: 'Close the panel' }).click()
  await answer(page).getByRole('button', { name: 'Habit tracker' }).click()
  await expect(inside(page).getByText('2 days')).toBeVisible()
  await page.reload()
  await toPage(page)
  await page.getByRole('button', { name: 'Habit tracker', exact: true }).click()
  await expect(inside(page).getByText('2 days')).toBeVisible()

  // a newer version goes on with it
  await panel(page).getByRole('button', { name: 'Show the chat' }).click()
  await make(page, HABITS.replace('Habit tracker</h1>', 'My habits</h1>'))
  await expect(panel(page)).toContainText('2 of 2')
  await expect(inside(page).getByText('My habits')).toBeVisible()
  await expect(inside(page).getByText('2 days')).toBeVisible()
  await panel(page).getByRole('button', { name: 'Start over' }).click()
  await expect(inside(page).getByText('0 days')).toBeVisible()
})

test.describe('with a mistake in it', () => {
  test.use({ broken: true })

  test('a diagram is drawn, also with a small mistake in it', async ({ page, open }) => {
    await open('strata')
    await make(page, DIAGRAM)
    await expect(inside(page).locator('svg .node')).toHaveCount(4)
    await expect(inside(page).getByText('Rain (water)')).toBeVisible()
    await make(page, BROKEN_DIAGRAM)
    await expect(panel(page)).toContainText('Something in it doesn’t work.')
    await expect(inside(page).locator('svg')).toHaveCount(0)
  })

  test('the model can be asked to repair what is broken', async ({ page, open }) => {
    await open('strata')
    await make(page, BROKEN)
    await expect(panel(page)).toContainText('nowInWords is not defined')
    await panel(page).getByRole('button', { name: 'Ask to repair it' }).click()
    const question = page.locator('.bubble').last()
    await expect(question).toContainText('“Clock” doesn’t work. It says: Uncaught ReferenceError: nowInWords is not defined')
    await expect(question).toContainText("document.getElementById('time').textContent = nowInWords()")
    await expect(page.getByRole('article')).toHaveCount(2)
    await expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeVisible()
    await make(page, REPAIRED)
    await expect(inside(page).getByText('noon')).toBeVisible()
    await expect(panel(page)).not.toContainText('doesn’t work')
    // an older version says what is wrong, but only the latest is worth repairing
    await panel(page).getByRole('button', { name: 'Older version' }).click()
    await expect(panel(page)).toContainText('nowInWords is not defined')
    await expect(panel(page).getByRole('button', { name: 'Ask to repair it' })).toHaveCount(0)
  })
})

test('all creations on one page', async ({ page, open }) => {
  await open('strata')
  await toPage(page)
  await expect(page.getByText('Nothing here yet')).toBeVisible()
  await page.getByRole('button', { name: 'Start a chat' }).click()
  await make(page, PAGES.d3!.replace('<title>Test', '<title>Bars'))
  await page.getByRole('button', { name: 'New chat' }).click()
  await expect(answer(page)).toHaveCount(0)
  await make(page, DIAGRAM.replace('graph TD', '---\ntitle: Rain\n---\ngraph TD'))
  await make(page, '```glsl water.glsl\nfloat a;\nfloat b;\n```')
  await toPage(page)
  const cells = page.getByRole('listitem')
  await expect(cells).toHaveText([/^Rain.*Diagram/, /^Bars.*App/])
  await page.getByRole('button', { name: 'Diagrams' }).click()
  await expect(cells).toHaveText([/^Rain/])
  await page.getByRole('button', { name: 'All', exact: true }).click()
  await page.getByRole('textbox', { name: 'Find a creation' }).fill('bar')
  await expect(cells).toHaveText([/^Bars/])
  await page.getByRole('textbox', { name: 'Find a creation' }).fill('')

  await page.getByRole('button', { name: 'Options for Bars' }).click()
  await page.getByRole('button', { name: 'Pin', exact: true }).click()
  await expect(cells).toHaveText([/^Bars/, /^Rain/])
  await page.getByRole('button', { name: 'Options for Rain' }).click()
  await page.getByRole('button', { name: 'Remove from here' }).click()
  await expect(cells).toHaveCount(1)
  await page.getByRole('button', { name: 'Undo' }).click()
  await expect(cells).toHaveCount(2)

  // it opens large, and leads back
  await cells.last().getByRole('button', { name: 'Rain', exact: true }).click()
  await expect(inside(page).locator('svg .node')).toHaveCount(4)
  await expect(box(page)).toBeHidden()
  await panel(page).getByRole('button', { name: 'Show the chat' }).click()
  await expect(box(page)).toBeVisible()
  await panel(page).getByRole('button', { name: 'Back to your creations' }).click()
  await expect(cells).toHaveCount(2)
})

test('making it larger does not start it again', async ({ page, open }) => {
  await open('strata')
  await make(page, '```html Counter\n<!doctype html>\n<button onclick="textContent = Number(textContent) + 1">0</button>\n```')
  await inside(page).getByRole('button').click()
  await panel(page).getByRole('button', { name: 'Fill the window' }).click()
  await expect(box(page)).toBeHidden()
  await expect(inside(page).getByRole('button', { name: '1' })).toBeVisible()
  await inside(page).getByRole('button').click()
  await panel(page).getByRole('button', { name: 'Show the chat' }).click()
  await expect(inside(page).getByRole('button', { name: '2' })).toBeVisible()
  // an answer to something else leaves it alone
  await make(page, 'only words')
  await expect(inside(page).getByRole('button', { name: '2' })).toBeVisible()
})

test('what the person opens stays open while something else is being written', async ({ page, open }) => {
  await open('strata')
  await make(page, DIAGRAM)
  await ask(page, `Write this:\n\`\`\`glsl water.glsl\n${'float a;\n'.repeat(500)}\`\`\``)
  await expect(panel(page).getByRole('heading')).toHaveText('water.glsl')
  await toPage(page)
  await page.getByRole('button', { name: 'Flowchart', exact: true }).click()
  await expect(inside(page).locator('svg .node')).toHaveCount(4)
  await panel(page).getByRole('button', { name: 'Show the chat' }).click()
  await expect(page.getByRole('button', { name: 'Stop' })).toBeVisible()
  await expect(panel(page).getByRole('heading')).toHaveText('Flowchart')
})

test('what a page says is believed only when it has the right shape', async ({ page, open }) => {
  const address = await open('strata')
  await make(page, `\`\`\`html Odd
<!doctype html><p>said</p><script>
for (const creation of [null, 1, { keep: [] }, { keep: { a: 1 } }, { keep: 'x' }, { trouble: {} }, { trouble: 5 }]) parent.postMessage({ creation }, '*')
parent.postMessage({ creation: { keep: { b: 'x'.repeat(3000000) } } }, '*')
</script>
\`\`\``)
  await expect(inside(page).getByText('said')).toBeVisible()
  await expect(page.getByText('no more room')).toBeVisible()
  await expect(panel(page)).not.toContainText('doesn’t work')
  const { chats } = await (await page.request.post(`${address}/api/call/creations`, { data: { from: 0 } })).json()
  const kept = await page.request.post(`${address}/api/call/creation_kept`, { data: { id: `${chats[0].answers[0].id}/0` } })
  expect(await kept.json()).toEqual({})
})

test('the page of a project has what was made in it, and leads there and back', async ({ page, open }) => {
  await open('strata')
  await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('dialog').getByLabel('Name').fill('Health')
  await page.getByRole('dialog').getByRole('button', { name: 'Create' }).click()
  await make(page, HABITS)
  await expect(panel(page)).toHaveCount(1)
  const health = page.locator('.topbar-title').getByRole('button', { name: 'Health' })
  await health.click()
  const made = page.getByRole('region', { name: 'Creations' })
  await expect(made.getByRole('listitem')).toHaveCount(1)
  await expect(made.getByRole('listitem')).toContainText('Main chat')
  await made.getByRole('button', { name: 'Habit tracker', exact: true }).click()
  await expect(inside(page).getByRole('button', { name: 'Done today' })).toBeVisible()
  await panel(page).getByRole('button', { name: 'Back to Health' }).click()
  await expect(page.getByRole('heading', { name: 'Health', level: 1 })).toBeVisible()

  await made.getByRole('button', { name: 'Options for Habit tracker' }).click()
  await page.getByRole('button', { name: 'Remove from here' }).click()
  await expect(made.getByRole('listitem')).toHaveCount(0)
  await made.getByRole('button', { name: 'Undo' }).click()
  await expect(made.getByRole('listitem')).toHaveCount(1)
  // what was made elsewhere is not here
  await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'New chat' }).click()
  await make(page, HABITS)
  await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Health', exact: true }).click()
  await expect(made.getByRole('listitem')).toHaveCount(1)
})
