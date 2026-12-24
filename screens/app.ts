// The real phone app on a pretend phone, linked to a PC with pretend models. Unlike the tests in *.spec.ts
// nothing here plays the app: this is the APK, its web view, its scanner and its line.
// Usage: node screens/app.ts <APK for trying> <APK for publishing>. A pretend phone must be running, with nothing
// else connected to adb. The second APK doesn't let anybody look inside, so only the PC can say that it works.

import { execFileSync, spawn } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { _android, chromium, type AndroidDevice, type Page } from 'playwright'
import { expect } from 'playwright/test'
import { PLAYGROUND } from './pieces.ts'

const APP = 'app.prometheus.phone'
const PICTURES = 'test-results/app'
/** A pretend phone on a computer without its own processor for it takes its time. */
const SLOW = { timeout: Number(process.env.SLOW ?? 30_000) }

const adb = (...args: string[]) => execFileSync('adb', args, { encoding: 'utf8', maxBuffer: 1 << 28, timeout: 60_000 })
const press = (key: 'BACK' | 'HOME') => adb('shell', 'input', 'keyevent', `KEYCODE_${key}`)
/** What the person has in front of them, which may be another app. */
const inFront = () => /mCurrentFocus=.*?([\w.]+\/[\w.]+)/.exec(adb('shell', 'dumpsys', 'window'))?.[1] ?? ''

const open = (...more: string[]) => adb('shell', 'am', 'start', '-W', '-n', `${APP}/.Screen`, ...more)

/** What stands on the screen of the phone, in the app or anywhere else. */
const written = () => {
  try {
    return adb('exec-out', 'uiautomator', 'dump', '/dev/tty')
  } catch {
    return '' // it can't be read while something moves
  }
}

async function until(what: string, is: () => unknown) {
  for (const end = Date.now() + SLOW.timeout; Date.now() < end; await new Promise((ok) => setTimeout(ok, 500))) if (await is()) return
  throw new Error(`Never: ${what}`)
}

/** What went wrong, in the report of the test itself: the words and a small picture of the phone, and what it noted. */
async function report() {
  let own = ''
  try {
    own = adb('logcat', '-d', `--pid=${adb('shell', 'pidof', APP).trim()}`)
  } catch {
    own = 'the app is not running'
  }
  console.log(`In front: ${inFront()}\nOn the screen: ${[...written().matchAll(/ text="([^"]+)"/g)].map((m) => m[1]).join(' | ')}`)
  console.log([...adb('logcat', '-d', '-b', 'crash').split('\n').slice(-40), ...own.split('\n').filter((line) => !line.includes('avc:')).slice(-50)].join('\n'))
  const seen = execFileSync('adb', ['exec-out', 'screencap', '-p'], { maxBuffer: 1 << 28, timeout: 60_000 }).toString('base64')
  const browser = await chromium.launch()
  const page = await browser.newPage({ viewport: { width: 360, height: 800 } })
  await page.setContent(`<body style="margin:0"><img width="360" src="data:image/png;base64,${seen}">`)
  console.log(`data:image/jpeg;base64,${(await page.screenshot({ type: 'jpeg', quality: 40 })).toString('base64')}`)
  await browser.close()
}

/** Goes on after a mistake, so that one try shows all of them. */
async function step(name: string, how: () => Promise<unknown>) {
  const began = Date.now()
  const took = () => `(${((Date.now() - began) / 1000).toFixed(1)} s)`
  try {
    await Promise.race([how(), new Promise((_, no) => setTimeout(() => no(new Error('It hangs')), 5 * SLOW.timeout))])
    console.log(`ok    ${name} ${took()}`)
  } catch (e) {
    process.exitCode = 1
    console.log(`WRONG ${name} ${took()}\n${e instanceof Error ? e.message : e}`)
    await report()
  } finally {
    writeFileSync(`${PICTURES}/${name.replace(/\W+/g, '-')}.png`, execFileSync('adb', ['exec-out', 'screencap', '-p'], { maxBuffer: 1 << 28, timeout: 60_000 }))
  }
}

/** Taps on words that are not part of a page. */
async function tap(words: string) {
  let at: RegExpExecArray | null = null
  await until(`"${words}" is there`, () => (at = new RegExp(`text="${words}"[^>]*bounds="\\[(\\d+),(\\d+)\\]\\[(\\d+),(\\d+)\\]"`).exec(written())))
  const [left, top, right, bottom] = at!.slice(1).map(Number)
  adb('shell', 'input', 'tap', String((left! + right!) / 2), String((top! + bottom!) / 2))
}

/** The PC, and how to tell it something. */
async function openPc() {
  const child = spawn('target/debug/bridge', ['dist', 'strata'], { stdio: ['ignore', 'pipe', 'inherit'] })
  const address = await new Promise<string>((ok) => child.stdout.once('data', (d) => ok(String(d).trim())))
  const phones = async (what: object) => (await fetch(`${address}/api/shell/phones`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ what }) })).json()
  await phones({ ask: 'set', on: true })
  await until('the line of the PC is ready', async () => (await phones({ ask: 'state' })).reach.state === 'ready')
  return { phones, stop: () => child.kill() }
}

/** The page in the app. It is another one after the app was closed. */
async function screen(phone: AndroidDevice): Promise<Page> {
  const page = await (await phone.webView({ pkg: APP }, SLOW)).page()
  page.setDefaultTimeout(SLOW.timeout)
  // Playwright would keep the page light, whatever the phone is
  await page.emulateMedia({ colorScheme: null })
  return page
}

/** The person swipes the app away and opens it again. */
async function reopen(phone: AndroidDevice): Promise<Page> {
  adb('shell', 'am', 'force-stop', APP)
  await until('the page of the app that was closed is gone', () => !phone.webViews().some((v) => v.pkg() === APP))
  open()
  return screen(phone)
}

/** Hangs the code on the wall that the camera of the pretend phone looks at. */
async function showCamera(code: { path: string; size: number }) {
  const browser = await chromium.launch()
  const page = await browser.newPage({ viewport: { width: 800, height: 800 } })
  await page.setContent(`<body style="margin:0;background:#fff"><svg viewBox="-4 -4 ${code.size + 8} ${code.size + 8}" shape-rendering="crispEdges"><path d="${code.path}"/></svg>`)
  const picture = `${process.cwd()}/${PICTURES}/code-${Date.now()}.png`
  await page.screenshot({ path: picture })
  await browser.close()
  adb('emu', 'virtualscene-image', 'wall', picture)
}

mkdirSync(PICTURES, { recursive: true })
const pc = await openPc()
const [phone] = await _android.devices()
if (!phone) throw new Error('There is no pretend phone')
const main = expect.configure(SLOW)
const box = (page: Page) => page.getByRole('textbox', { name: 'Your message' })
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const answer = (page: Page) => page.getByRole('article').last()
const say = async (page: Page, words: string) => {
  await box(page).fill(words)
  await button(page, 'Send').click()
  await main(answer(page).getByRole('button', { name: 'Copy answer' })).toBeVisible()
}
const files = () => adb('shell', 'ls', '/sdcard/Download')

try {
  adb('install', '-r', process.argv[2]!)
  adb('shell', 'pm', 'clear', APP)
  adb('shell', 'cmd', 'uimode', 'night', 'no')
  open()
  let page = await screen(phone)

  await step('opens with how to link a PC', async () => {
    await main(page.getByRole('heading', { name: 'Link your PC' })).toBeVisible()
  })

  await step('scans the code on the PC', async () => {
    await showCamera(await pc.phones({ ask: 'add' }))
    await button(page, 'Scan the code').click()
    await tap('While using the app')
    await main(page.getByRole('heading', { name: 'This phone is connected' })).toBeVisible()
    expect(page.url()).toMatch(/^http:\/\/127\.0\.0\.1:\d+\/$/)
    const { phones } = await pc.phones({ ask: 'state' })
    expect(phones).toHaveLength(1)
    console.log(`      the PC calls it ${phones[0].name}`)
  })

  // the rest can be tried without the camera too
  if (!(await pc.phones({ ask: 'state' })).phones.length) {
    if (inFront().endsWith('.Scanner')) press('BACK')
    open('--es', 'scanned', `'${(await pc.phones({ ask: 'add' })).url}'`)
  }

  await step('chats', async () => {
    await button(page, 'Start').click()
    await say(page, 'from the app')
    await main(answer(page)).toContainText('You said: from the app')
  })

  await step('runs a page in the side panel and saves it', async () => {
    await say(page, `Write this:\n${PLAYGROUND}`)
    await answer(page).getByRole('button', { name: 'Wave playground' }).click()
    const panel = page.getByRole('complementary', { name: 'Side panel' })
    const inside = panel.frameLocator('iframe')
    await inside.getByRole('slider', { name: 'Wave height' }).fill('9')
    await main(inside.getByText('Height 9')).toBeVisible()
    await panel.getByRole('button', { name: /^Save/ }).click()
    await until('the file is in the downloads', () => files().includes('Wave playground.html'))
  })

  await step('goes back, first out of the panel, then out of the chat', async () => {
    press('BACK')
    await main(page.getByRole('complementary', { name: 'Side panel' })).toHaveCount(0)
    await main(answer(page)).toBeVisible()
    press('BACK')
    await main(page.getByRole('heading', { name: 'What are we' })).toBeVisible()
  })

  await step('reaches nothing but the PC', async () => {
    const tries = await page.evaluate(async () => {
      const seen = async (what: Promise<unknown>) => what.then(() => 'got out', () => 'closed')
      const picture = (at: string) => new Promise((ok, no) => { Object.assign(new Image(), { onload: ok, onerror: no, src: at }) })
      return [await seen(fetch('https://api.github.com/zen')), await seen(fetch('http://10.0.2.2:5037')), await seen(picture('https://github.com/favicon.ico'))]
    })
    expect(tries).toEqual(['closed', 'closed', 'closed'])
  })

  await step('opens the pictures of the phone, and goes on without one', async () => {
    await button(page, 'Add files').click()
    await page.getByRole('dialog').getByRole('button', { name: 'Choose pictures' }).click()
    await until('the pictures are there', () => !inFront().startsWith(APP))
    press('BACK')
    await until('the app is back', () => inFront().startsWith(APP))
    await say(page, 'still here')
  })

  await step('puts everything into one file', async () => {
    await button(page, 'Open the menu').click()
    await page.getByRole('dialog').getByRole('button', { name: 'Settings', exact: true }).click()
    await button(page, 'Export').click()
    await until('the file is in the downloads', () => /\.zip/.test(files()))
  })

  await step('follows the phone into the dark', async () => {
    adb('shell', 'cmd', 'uimode', 'night', 'yes')
    await main(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  })

  await step('opens again where the chats are', async () => {
    page = await reopen(phone)
    await main(box(page)).toBeVisible()
    await button(page, 'Open the menu').click()
    await main(page.getByRole('dialog')).toContainText('Softer water waves')
    press('BACK')
  })

  await step('says when it was removed on the PC', async () => {
    const { phones } = await pc.phones({ ask: 'state' })
    await pc.phones({ ask: 'remove', id: phones[0].id })
    await main(page.getByText('This phone is not linked to your PC, or it was removed there.')).toBeVisible()
  })

  await step('says when the PC is away', async () => {
    pc.stop()
    page = await reopen(phone)
    await main(page.getByRole('heading', { name: 'Your PC can’t be reached' })).toBeVisible()
  })

  // ---- only to find out why this fails sometimes
  const words = () => [...written().matchAll(/ text="([^"]+)"/g)].map((m) => m[1]).slice(0, 4).join(' | ')
  const waits = async (what: string, is: () => unknown, seconds = 25) => {
    const began = Date.now()
    while (Date.now() - began < seconds * 1000) {
      if (await is()) return console.log(`DIAG ${what}: yes after ${((Date.now() - began) / 1000).toFixed(1)} s`), true
      await new Promise((ok) => setTimeout(ok, 250))
    }
    return console.log(`DIAG ${what}: NO. ${words()}`), false
  }
  const others: Awaited<ReturnType<typeof openPc>>[] = []
  for (let n = 1; n <= 4; n++) {
    await step(`published ${n}`, async () => {
      const other = await openPc()
      others.push(other)
      const here = async () => (await other.phones({ ask: 'state' })).phones[0]?.here
      const code = await other.phones({ ask: 'add' })
      console.log(`DIAG ${n}: ${code.url.split('#')[1]}`)
      await showCamera(code)
      adb('uninstall', APP)
      adb('install', process.argv[3]!)
      open()
      await tap('Scan the code')
      await tap('While using the app')
      await waits(`${n} left the scanner`, () => !inFront().endsWith('.Scanner'), 40)
      if (await waits(`${n} linked at once`, here)) return
      await tap('Try now')
      if (await waits(`${n} linked after Try now`, here)) return
      await tap('Scan the code')
      await waits(`${n} linked after scanning again`, here)
    })
  }
  adb('uninstall', APP)
  adb('install', process.argv[2]!)
  for (let n = 1; n <= 6; n++) {
    await step(`by hand ${n}`, async () => {
      const other = await openPc()
      others.push(other)
      const here = async () => (await other.phones({ ask: 'state' })).phones[0]?.here
      adb('shell', 'pm', 'clear', APP)
      const code = await other.phones({ ask: 'add' })
      open('--es', 'scanned', `'${code.url}'`)
      if (await waits(`by hand ${n} linked at once`, here)) return
      await tap('Try now')
      await waits(`by hand ${n} linked after Try now`, here)
    })
  }
  for (const other of others) other.stop()
} finally {
  pc.stop()
  await phone.close()
}
process.exit() // with 1 after a mistake
