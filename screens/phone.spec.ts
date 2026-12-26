import type { Page, Response } from 'playwright/test'
import { answer, ask } from './run'
import { back, box, expect, menu, newCode, say, tellPc, test, wishes } from './phones'
import { PLAYGROUND, WATER } from './pieces'

const own = (pc: Page) => pc.getByRole('region', { name: 'On your phone' })
const button = (phone: Page, name: string) => phone.getByRole('button', { name, exact: true })
const dialog = (phone: Page) => phone.getByRole('dialog')
const finished = (phone: Page) => expect(answer(phone).getByRole('button', { name: 'Copy answer' })).toBeVisible({ timeout: 15_000 })

test('the PC leads the person to a phone that is added, and removes it', async ({ page: pc, open, newPhone }) => {
  const address = await open('strata')
  await button(pc, 'Settings').click()
  await expect(own(pc)).toContainText('Off. Nothing outside this PC can open Prometheus.')
  // looking at it and leaving changes nothing
  const use = own(pc).getByRole('switch', { name: 'Use Prometheus from my phone' })
  await own(pc).getByRole('button', { name: 'Add a phone' }).click()
  await expect(dialog(pc).getByRole('img', { name: 'Code to scan with your phone' })).toBeVisible()
  await dialog(pc).getByRole('button', { name: 'Cancel' }).click()
  await expect(use).not.toBeChecked()
  const made = pc.waitForResponse((r) => r.request().postData()?.includes('"add"') ?? false, { timeout: 15_000 })
  await own(pc).getByRole('button', { name: 'Add a phone' }).click()
  const { url } = await (await made).json()
  await expect(dialog(pc).getByRole('img', { name: 'Code to scan with your phone' })).toBeVisible()

  await expect(use).toBeChecked()

  const { phone, link } = await newPhone()
  await link(url)
  await expect(phone.getByRole('heading', { name: 'This phone is connected' })).toBeVisible()
  // the code is gone from the address, and with it from the history of the browser
  expect(phone.url()).not.toContain('pair')
  await expect(dialog(pc)).toContainText('Pixel 8 is connected')
  await dialog(pc).getByRole('button', { name: 'Done' }).click()
  await expect(own(pc).getByRole('group', { name: 'Pixel 8' })).toContainText('Connected now')
  await button(phone, 'Start').tap()
  await expect(box(phone)).toBeVisible()

  // the same code for a second phone, which gets nothing at all
  const other = await newPhone()
  expect(((await other.link(url)) as Response | null)?.status()).toBe(401)

  await own(pc).getByRole('button', { name: 'Remove' }).click()
  await dialog(pc).getByRole('button', { name: 'Remove' }).click()
  await expect(own(pc).getByRole('group', { name: 'Pixel 8' })).toHaveCount(0)
  await expect(phone.getByRole('heading', { name: 'Link your PC' })).toBeVisible()
  await expect(phone.getByText('This phone is not linked to your PC, or it was removed there.')).toBeVisible()
  await button(phone, 'Scan the code').tap()
  expect(await wishes(phone)).toEqual([{ do: 'keep' }, { do: 'scan' }])
  expect(await tellPc(address, 'shell', 'phones', { what: { ask: 'state' } })).toMatchObject({ phones: [] })
})

test('a chat goes on from one to the other, both ways and at once', async ({ page: pc, add }) => {
  const { phone } = await add('strata')
  await say(phone, 'from the phone')
  await expect(answer(phone)).toContainText('You said: from the phone')
  await finished(phone)
  // the model gives the chat its name a moment after the answer
  await expect(phone.locator('.bar-title h1')).toHaveText('Softer water waves')
  // Keep the home composer on screen while the PC opens the chat. It must not start a second chat.
  let resume = () => {}
  const held = new Promise<void>((ok) => { resume = ok })
  await pc.route('**/api/call/chat', async (route) => {
    await held
    await route.continue()
  }, { times: 1 })
  await box(pc).fill('unsent draft')
  await pc.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Softer water waves', exact: true }).click()
  try {
    await expect(pc.locator('.composer textarea')).toBeDisabled()
  } finally {
    resume()
  }
  await expect(answer(pc)).toContainText('You said: from the phone')
  await ask(pc, 'from the PC')
  for (const screen of [phone, pc]) {
    await expect(answer(screen)).toContainText('You said: from the PC')
    await expect(screen.locator('.messages .question')).toHaveCount(2)
  }
  // renamed on the phone, by its own menu
  await button(phone, 'Options for this chat').tap()
  await dialog(phone).getByRole('button', { name: 'Rename' }).tap()
  await dialog(phone).getByRole('textbox', { name: 'Chat name' }).fill('Both')
  await dialog(phone).getByRole('button', { name: 'Save' }).tap()
  await expect(phone.locator('.bar-title h1')).toHaveText('Both')
  await expect(pc.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Both', exact: true })).toBeVisible()
})

test('an answer that ends while everything is read again does not leave the chat waiting', async ({ add }) => {
  const { phone, pc } = await add('strata')
  let release = () => {}
  let read = 0
  const ended = new Promise<void>((ok) => { release = ok })
  await phone.route('**/api/call/start', async (r) => {
    read++
    const early = await tellPc(pc, 'call', 'start', {})
    if (read === 1) await ended
    await r.fulfill({ json: early })
  })
  await say(phone, 'slowly')
  // something else changed on the PC, so the phone reads everything while the answer is written
  await tellPc(pc, 'call', 'write_fact', { id: null, text: 'A fact', kind: 'you', projectId: null })
  await expect.poll(() => read).toBe(1)
  await finished(phone)
  release()
  await expect.poll(() => read).toBeGreaterThan(1)
  await box(phone).fill('next')
  await expect(button(phone, 'Send')).toBeEnabled()
})

test('what it thinks is one tap away', async ({ add }) => {
  const { phone } = await add('strata')
  await say(phone, 'think hard')
  const thoughts = answer(phone).getByRole('group', { name: 'Its thoughts' })
  const status = answer(phone).getByRole('status').getByRole('button')
  await expect(status).toHaveText('Thinking')
  await expect(thoughts).toContainText('Thought 20.')
  // whole lines, the newest at the end
  expect(await thoughts.evaluate((el) => [el.scrollHeight - el.scrollTop - el.clientHeight, el.clientHeight / parseFloat(getComputedStyle(el).lineHeight)].map(Math.round))).toEqual([0, 16])
  await expect(status).toHaveText(/Worked for/)
  await expect(thoughts).toHaveCount(0)
  await status.tap()
  await expect(thoughts).toContainText('Thought 1.')
  await status.tap()
  await expect(thoughts).toHaveCount(0)
})

test('the enter key makes a new line, and nothing opens the keyboard by itself', async ({ add }) => {
  const { phone } = await add('strata')
  await expect(box(phone)).not.toBeFocused()
  await box(phone).fill('one')
  await box(phone).press('Enter')
  await box(phone).pressSequentially('two')
  await expect(box(phone)).toHaveValue('one\ntwo')
  await phone.getByRole('button', { name: 'Choose a model and how long it thinks' }).tap()
  await expect(dialog(phone).getByRole('textbox', { name: 'Find a model' })).not.toBeFocused()
  await dialog(phone).getByRole('button', { name: 'High' }).tap()
  await dialog(phone).getByRole('button', { name: 'Gemma 4 12B', exact: false }).first().tap()
  await expect(dialog(phone)).toHaveCount(0)
  await expect(phone.getByRole('button', { name: 'Choose a model and how long it thinks' })).toContainText('Gemma 4 12B')
})

test('a file is added from the phone', async ({ add }) => {
  const { phone } = await add('strata')
  await button(phone, 'Add to your message').tap()
  const picked = phone.waitForEvent('filechooser')
  await dialog(phone).getByRole('button', { name: 'Choose a file' }).tap()
  await (await picked).setFiles([{ name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('waves') }])
  await expect(dialog(phone)).toHaveCount(0)
  await expect(phone.locator('.composer .chip')).toContainText('notes.txt')
  await button(phone, 'Add to your message').tap()
  const photo = phone.waitForEvent('filechooser')
  await dialog(phone).getByRole('button', { name: 'Take a photo' }).tap()
  await photo
  await expect(phone.locator('.composer input[type=file]')).toHaveAttribute('capture', '')
})

test('the back button closes what is open, then leads back', async ({ add }) => {
  const { phone } = await add('strata')
  await say(phone, 'first')
  await finished(phone)
  await menu(phone, 'Settings')
  await expect(phone.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible()
  await button(phone, 'Open the menu').tap()
  await expect(dialog(phone)).toBeVisible()
  await back(phone)
  await expect(dialog(phone)).toHaveCount(0)
  await expect(phone.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible()
  await back(phone)
  await expect(answer(phone)).toContainText('You said: first')
  await button(phone, 'Options for this chat').tap()
  await dialog(phone).getByRole('button', { name: 'Delete' }).tap()
  await expect(dialog(phone)).toContainText('Delete this chat?')
  await back(phone)
  await expect(dialog(phone)).toHaveCount(0)
  await expect(answer(phone)).toBeVisible()
  // the browser may throw the page away while another app is used
  await phone.reload()
  await expect(answer(phone)).toContainText('You said: first')
  await back(phone)
  await expect(phone.getByRole('heading', { name: 'What are we' })).toBeVisible()
})

test('a project, with what only the PC can do', async ({ page: pc, add }) => {
  const { phone, pc: address } = await add('strata,github')
  await menu(phone, 'Projects')
  await button(phone, 'New project').tap()
  await dialog(phone).getByRole('textbox', { name: 'Name' }).fill('Boat')
  await dialog(phone).getByRole('button', { name: 'Create' }).tap()
  await expect(phone.getByRole('heading', { name: 'Boat', level: 1 })).toBeVisible()
  const about = phone.getByRole('complementary', { name: 'About this project' })
  await expect(about.getByText('You choose the folder on the PC')).toBeVisible()
  await expect(about.getByRole('button', { name: 'Choose a folder' })).toHaveCount(0)
  await about.getByRole('button', { name: 'Edit instructions' }).tap()
  await dialog(phone).getByRole('textbox', { name: 'Instructions' }).fill('Speak slowly.')
  await dialog(phone).getByRole('button', { name: 'Save' }).tap()
  await expect(about).toContainText('Speak slowly.')
  // chosen on the PC, it appears here
  const { projects } = await tellPc<{ projects: { id: string }[] }>(address, 'call', 'start', {})
  await tellPc(address, 'shell', 'choose_folder', { id: projects[0]!.id })
  await pc.reload()
  await phone.reload()
  await expect(about.getByText('You open or change the folder on the PC')).toBeVisible()
  await say(phone, 'Use: delete {"path":"src/old.js","why":"Nothing uses it."}')
  const card = answer(phone).getByRole('region', { name: 'Needs your approval' })
  await expect(card).toContainText('Delete old.js?', { timeout: 15_000 })
  await card.getByRole('button', { name: 'Delete' }).tap()
  await expect(answer(phone).getByRole('region', { name: 'What changed' })).toContainText('src/old.js', { timeout: 15_000 })
})

test('the files of a project open, and what a model did with one is a tap away', async ({ add }) => {
  const { phone } = await add('strata')
  await menu(phone, 'Projects')
  await button(phone, 'New project').tap()
  await dialog(phone).getByRole('textbox', { name: 'Name' }).fill('Boat')
  await dialog(phone).getByRole('button', { name: 'Create' }).tap()
  const page = (acts: string) => `<!doctype html><h1>Roadmap</h1><ul>${acts}</ul><button onclick="this.textContent = 'Done'">Mark as done</button>`
  await phone.locator('aside input[type=file]').setInputFiles({ name: 'roadmap.html', mimeType: 'text/html', buffer: Buffer.from(page('<li>Act 1</li>')) })
  await button(phone, 'Open roadmap.html').tap()
  const inside = phone.frameLocator('iframe')
  await inside.getByRole('button', { name: 'Mark as done' }).tap()
  await expect(inside.getByRole('button', { name: 'Done' })).toBeVisible()
  await phone.screenshot({ path: process.env.SHOTS ? `${process.env.SHOTS}/phone-file.png` : undefined })
  await back(phone)
  await expect(phone.getByRole('heading', { name: 'Boat', level: 1 })).toBeVisible()
  await phone.screenshot({ path: process.env.SHOTS ? `${process.env.SHOTS}/phone-project.png` : undefined })

  await say(phone, `Use: change_project_file ${JSON.stringify({ name: 'roadmap.html', text: page('<li>Act 1</li>\n<li>Act 2</li>') })}`)
  await finished(phone)
  // it would cover the answer, so it waits to be opened
  await expect(phone.locator('iframe')).toHaveCount(0)
  const file = answer(phone).getByRole('button', { name: /^roadmap\.html/ })
  await expect(file).toContainText('Changed and saved')
  await phone.screenshot({ path: process.env.SHOTS ? `${process.env.SHOTS}/phone-changed.png` : undefined })
  await file.tap()
  await expect(inside.getByRole('listitem')).toHaveText(['Act 1', 'Act 2'])
  await back(phone)
  await answer(phone).getByRole('button', { name: 'Undo' }).tap()
  await expect(file).toContainText('The change was taken back')
})

test('the side panel takes the screen, and a page really runs in it', async ({ add }) => {
  const { phone } = await add('strata')
  const panel = phone.getByRole('complementary', { name: 'Side panel' })
  await say(phone, `Write this:\n${WATER}`)
  await finished(phone)
  await expect(panel).toHaveCount(0)
  await answer(phone).getByRole('button', { name: 'water.glsl' }).tap()
  await expect(panel).toContainText('* 0.06')
  expect((await panel.boundingBox())!.width).toBe(412)
  await back(phone)
  await expect(panel).toHaveCount(0)
  await say(phone, `Write this:\n${PLAYGROUND}`)
  await finished(phone)
  await answer(phone).getByRole('button', { name: 'Wave playground' }).tap()
  const inside = panel.frameLocator('iframe')
  await inside.getByRole('slider', { name: 'Wave height' }).fill('9')
  await expect(inside.getByText('Height 9')).toBeVisible()
  await panel.getByRole('button', { name: /^Save/ }).tap()
  expect(await wishes(phone)).toEqual([{ do: 'keep' }, { do: 'save', name: 'Wave playground.html', text: expect.stringContaining('Wave height') }])
})

test('the PC goes away in the middle of an answer and comes back', async ({ add }) => {
  const { phone, road } = await add('strata')
  await say(phone, 'before')
  await finished(phone)
  road.cut()
  await expect(phone.getByRole('heading', { name: 'Your PC can’t be reached' })).toBeVisible({ timeout: 8000 })
  road.mend()
  await button(phone, 'Try now').tap()
  await expect(dialog(phone)).toHaveCount(0)
  await expect(answer(phone)).toContainText('You said: before')
  await say(phone, 'after')
  await expect(answer(phone)).toContainText('You said: after')
  // opened while the PC is off, once the browser kept nothing
  road.cut()
  await phone.reload().catch(() => null)
  await expect(phone.getByRole('heading', { name: 'Your PC can’t be reached' })).toBeVisible({ timeout: 8000 })
})

test('the phone keeps its own look, and can leave', async ({ page: pc, add }) => {
  const { phone, pc: address } = await add('strata')
  await menu(phone, 'Settings')
  await button(phone, 'Dark').tap()
  await button(phone, 'Large').tap()
  await expect(phone.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect(phone.locator('html')).toHaveCSS('font-size', '20px')
  await pc.reload()
  await expect(pc.locator('html')).toHaveAttribute('data-theme', 'light')
  await phone.reload()
  await expect(phone.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect(phone.getByRole('region', { name: 'Coding agent' })).toContainText('Only on the PC')
  await button(phone, 'Disconnect').tap()
  await dialog(phone).getByRole('button', { name: 'Disconnect' }).tap()
  // the app then shows its own page
  await expect.poll(() => wishes(phone)).toEqual([{ do: 'forget' }])
  expect(await tellPc(address, 'shell', 'phones', { what: { ask: 'state' } })).toMatchObject({ phones: [] })
})

test('nothing is wider than the phone, and every button has room for a finger', async ({ add }) => {
  const { phone, pc } = await add('strata,ollama')
  const project = await tellPc<{ id: string }>(pc, 'call', 'save_project', { id: null, name: 'A project with quite a long name for a phone', about: 'And a long line about it that goes on', icon: 'cube', colour: 'green', pinned: true })
  await tellPc(pc, 'call', 'write_fact', { id: null, text: 'A fact', kind: 'you', projectId: null })
  const files = await tellPc<{ id: string }>(pc, 'call', 'add_file', { name: 'A file with quite a long name for a phone.md', mime: 'text/plain', size: 5, text: 'Hello' })
  await tellPc(pc, 'call', 'add_project_file', { id: project.id, file: files.id })
  await phone.reload()
  const look = async (where: string) => {
    const wrong = await phone.evaluate(() => {
      const top = [...document.querySelectorAll('dialog[open]')].at(-1) ?? document.body
      return [...top.querySelectorAll('button, a, input, textarea')].flatMap((e) => {
        const r = (e.closest('label.find') ?? e).getBoundingClientRect()
        // what is inside words is as high as they are, and a switch can be tapped around it too
        if (!r.width || !r.height || e.matches('.readers button, .switch')) return []
        const name = e.getAttribute('aria-label') || e.textContent
        return [r.right > innerWidth + 1 || r.left < -1 ? `${name} sticks out` : '', r.height < 43 ? `${name} is only ${r.height} high` : ''].filter(Boolean)
      })
    })
    expect.soft(wrong, where).toEqual([])
    expect(await phone.evaluate(() => document.scrollingElement!.scrollWidth), where).toBeLessThanOrEqual(412)
  }
  await look('home')
  await button(phone, 'Open the menu').tap()
  await look('menu')
  await back(phone)
  await phone.getByRole('button', { name: 'Choose a model and how long it thinks' }).tap()
  await look('models')
  await back(phone)
  await say(phone, 'hello')
  await finished(phone)
  await look('chat')
  for (const page of ['Projects', 'Settings']) {
    await menu(phone, page)
    await look(page)
  }
  await button(phone, 'Open').tap()
  await look('memory')
  await button(phone, 'Back').tap()
  await menu(phone, 'Projects')
  await phone.getByRole('button', { name: 'A project with quite' }).tap()
  await look('project')
  await say(phone, 'hello')
  await finished(phone)
  await back(phone)
  await expect(phone.getByRole('region', { name: 'Conversations' }).getByRole('listitem')).toHaveCount(1)
  await look('project with a chat')
  await button(phone, 'Open A file with quite a long name for a phone.md').tap()
  await look('a file')
})

test('a second code makes the first one useless', async ({ add, newPhone }) => {
  const { pc } = await add('strata')
  const first = await newCode(pc)
  await newCode(pc)
  const { phone, link } = await newPhone()
  await link(first.url)
  await expect(phone.getByText('This code was already used or is too old.')).toBeVisible()
})
