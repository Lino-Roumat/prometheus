import { pdf } from './pdf'
import { answer, ask, box, expect, pickModel, test } from './run'

test('a first question becomes a named chat with a drawn answer', async ({ page, open }) => {
  await open('strata')
  await expect(page.getByRole('heading', { name: 'What are we making today?' })).toBeVisible()
  // the screen is looked at once a second in the end, so what is there for less than that can be missed
  await ask(page, 'think hard and write the code for softer waves')
  await expect(page.getByText('Thinking', { exact: true })).toBeVisible()
  await expect(answer(page).getByText('Worked for')).toBeVisible()
  await expect(answer(page).getByRole('button', { name: 'water.glsl' })).toBeVisible()
  await expect(answer(page).getByRole('cell', { name: '0.06' })).toBeVisible()
  await expect(page.locator('.topbar-title')).toHaveText('Softer water waves')
  await expect(page.getByRole('navigation').getByRole('button', { name: 'Softer water waves', exact: true })).toBeVisible()

  const panel = page.getByRole('complementary', { name: 'Side panel' })
  await panel.getByRole('button', { name: 'Copy', exact: true }).click()
  await expect(panel.getByRole('button', { name: 'Copied' })).toBeVisible()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/^vec3 wave[\s\S]*\}$/)

  await answer(page).getByRole('button', { name: /Worked for/ }).click()
  await expect(answer(page).getByText('Thought 60.')).toBeVisible()
})

test('what it thinks is right under Thinking, and the newest words stay in view', async ({ page, open }) => {
  await open('strata')
  await ask(page, 'think hard')
  const thoughts = answer(page).getByRole('group', { name: 'Its thoughts' })
  const status = answer(page).getByRole('status').getByRole('button')
  await expect(status).toHaveText('Thinking')
  const hidden = () => thoughts.evaluate((el) => ({ above: el.scrollTop, below: el.scrollHeight - el.scrollTop - el.clientHeight }))
  await expect.poll(async () => (await hidden()).above).toBeGreaterThan(100)
  expect((await hidden()).below).toBeLessThan(20)
  // whoever scrolls up to read is left alone
  await thoughts.hover()
  await page.mouse.wheel(0, -60)
  await expect.poll(async () => (await hidden()).below).toBeGreaterThan(100)

  // one press puts them away and brings them back
  await status.click()
  await expect(thoughts).toHaveCount(0)
  await status.click()
  await expect(thoughts).toContainText('Thought 1.')
  await expect(answer(page).getByText('Worked for')).toBeVisible()
  await page.getByRole('button', { name: 'Settings' }).click()
  await page.getByRole('navigation').getByRole('button', { name: 'Softer water waves', exact: true }).click()
  await expect(thoughts).toHaveCount(0)
  await status.click()
  await expect(thoughts).toContainText('Thought 60.')
  expect((await hidden()).above).toBe(0)
  await answer(page).getByRole('button', { name: /Token usage|tokens\/s/ }).hover()
  await expect(page.getByRole('tooltip')).toContainText(/Thought for[\d.]+ s/)
})

test('an answer can be stopped, tried again and its versions compared', async ({ page, open }) => {
  await open('ollama')
  await ask(page, 'write slowly')
  await expect(answer(page)).toContainText('word5')
  await page.getByRole('button', { name: 'Stop', exact: true }).click()
  await expect(answer(page).getByText('Stopped')).toBeVisible()
  await expect(answer(page)).not.toContainText('word60')

  await answer(page).getByRole('button', { name: 'Try again' }).click()
  await expect(answer(page).getByText('2 of 2')).toBeVisible({ timeout: 10_000 })
  await expect(answer(page)).toContainText('word60')
  await answer(page).getByRole('button', { name: 'Previous version' }).click()
  await expect(answer(page).getByText('1 of 2')).toBeVisible()
  await expect(answer(page)).not.toContainText('word60')
})

test('a question can be edited', async ({ page, open }) => {
  await open('ollama')
  await ask(page, 'first words')
  await expect(answer(page)).toContainText('You said: first words')
  await page.getByText('first words', { exact: true }).hover()
  await page.getByRole('button', { name: 'Edit question' }).click()
  const edit = page.getByRole('textbox', { name: 'Edit question' })
  await expect(edit).toHaveValue('first words')
  await edit.fill('better words')
  await edit.press('Enter')
  await expect(answer(page)).toContainText('You said: better words')
  await expect(page.getByText('2 of 2')).toBeVisible()
})

test('an answer goes on while another chat is read, and a second one waits', async ({ page, open }) => {
  await open('ollama')
  await ask(page, 'write slowly')
  await expect(answer(page)).toContainText('word3')
  await page.keyboard.press('Control+n')
  await ask(page, 'short one')
  await expect(page.getByText('Waiting for “write slowly” to finish')).toBeVisible()
  await expect(answer(page)).toContainText('You said: short one', { timeout: 10_000 })
  await page.getByRole('navigation').getByRole('button', { name: /^write slowly/ }).click()
  await expect(answer(page)).toContainText('word60')
  await expect(answer(page).getByText('Worked for')).toBeVisible()
})

test('opening a chat halfway shows every word once', async ({ page, open }) => {
  await open('ollama')
  await ask(page, 'write slowly')
  await expect(answer(page)).toContainText('word3')
  await page.getByRole('button', { name: 'Settings' }).click()
  await page.getByRole('navigation').getByRole('button', { name: /^write slowly/ }).click()
  await expect(answer(page).getByText('Worked for')).toBeVisible()
  const words = Array.from({ length: 60 }, (_, n) => `word${n + 1}`).join(' ')
  await expect(answer(page).locator('.markdown')).toHaveText(words)
})

test('a name that arrives while the chat is being read again is kept', async ({ page, open }) => {
  await open('ollama')
  // read by the core just before the name came, received by the screen just after
  let first = true
  await page.route('**/api/call/chat', async (route) => {
    const response = await route.fetch()
    if (!first) return route.fulfill({ response })
    first = false
    const old = await response.json()
    await new Promise((ok) => setTimeout(ok, 800))
    await route.fulfill({ json: { ...old, chat: { ...old.chat, title: 'About mountains' } } })
  })
  await ask(page, 'About mountains')
  await expect(page.getByRole('navigation').getByRole('button', { name: 'Softer water waves', exact: true })).toBeVisible()
  await expect(answer(page).getByText('Worked for')).toBeVisible()
  await expect(page.locator('.topbar-title')).toHaveText('Softer water waves')
})

test('problems are explained and can be tried again', async ({ page, open }) => {
  await open('ollama')
  await ask(page, 'too busy')
  await expect(answer(page).getByRole('alert')).toContainText('Ollama has reached its limit for now')
  await expect(answer(page).getByRole('alert')).toContainText('Too many requests today')
  await page.getByRole('button', { name: 'New chat' }).click()
  await ask(page, 'break it')
  await expect(answer(page)).toContainText('Half of an answer that')
  await expect(answer(page).getByRole('alert')).toContainText('What it wrote is kept')
  await expect(answer(page).getByRole('alert').getByRole('button', { name: 'Try again' })).toBeVisible()
})

test('files are added, shown and removed', async ({ page, open }) => {
  await open('ollama')
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64')
  const input = page.locator('input[type=file]')
  await input.setInputFiles([
    { name: 'waves.rs', mimeType: '', buffer: Buffer.from('fn wave() {}') },
    { name: 'sea.png', mimeType: 'image/png', buffer: png },
    { name: 'paper.pdf', mimeType: 'application/pdf', buffer: pdf('Tides follow the moon') },
  ])
  await expect(page.getByRole('img', { name: 'sea.png' })).toBeVisible()
  await expect(page.getByText('paper.pdf')).toBeVisible()
  await page.getByRole('button', { name: 'Remove waves.rs' }).click()
  await expect(page.getByText('waves.rs')).toHaveCount(0)
  await ask(page, 'look')
  await expect(answer(page)).toContainText('Tides follow the moon')
  await expect(page.locator('.question').getByRole('img', { name: 'sea.png' })).toBeVisible()

  await input.setInputFiles({ name: 'song.mp3', mimeType: 'audio/mpeg', buffer: Buffer.from([1, 0, 0, 2]) })
  await expect(page.getByRole('alert')).toContainText('This file is something else')
})

test('a model that cannot see refuses a picture and keeps the message', async ({ page, open }) => {
  await open('ollama')
  await pickModel(page, 'qwen3:8b')
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64')
  await page.locator('input[type=file]').setInputFiles({ name: 'sea.png', mimeType: 'image/png', buffer: png })
  await expect(page.getByRole('img', { name: 'sea.png' })).toBeVisible()
  await ask(page, 'what is this?')
  await expect(page.getByRole('alert')).toContainText('qwen3:8b can’t look at pictures')
  await expect(box(page)).toHaveValue('what is this?')
})
