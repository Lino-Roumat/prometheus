import { spawn, type ChildProcess } from 'node:child_process'
import { existsSync } from 'node:fs'
import { test as base, expect, type Page } from 'playwright/test'

/** Starts the real core with these pretend model apps and opens the interface on it. */
export const test = base.extend<{ open: (apps: string) => Promise<string>; broken: boolean }>({
  /** The page a model makes in this test has a mistake in it, which is not one of the app. */
  broken: [false, { option: true }],
  open: async ({ page, broken }, use) => {
    const started: ChildProcess[] = []
    const errors: string[] = []
    page.on('pageerror', (e) => errors.push(e.message))
    await use(async (apps) => {
      const program = `target/debug/bridge${process.platform === 'win32' ? '.exe' : ''}`
      if (!existsSync(program)) throw new Error('Run "cargo build -p prometheus-trial" first')
      const child = spawn(program, ['dist', apps], { stdio: ['ignore', 'pipe', 'inherit'] })
      started.push(child)
      const address = await new Promise<string>((ok) => child.stdout!.once('data', (d) => ok(String(d).trim())))
      await page.goto(address)
      await expect(page.getByRole('navigation', { name: 'Main' })).toBeVisible()
      return address
    })
    started.forEach((c) => c.kill())
    if (!broken) expect(errors).toEqual([])
  },
})

export const box = (page: Page) => page.getByRole('textbox', { name: 'Your message' })

export async function ask(page: Page, words: string) {
  await box(page).fill(words)
  // right after the start the models are still being looked for, and nothing can be sent yet
  await expect(page.getByRole('button', { name: 'Send', exact: true })).toBeEnabled()
  await box(page).press('Enter')
}

/** Picks a model in the message box. */
export async function pickModel(page: Page, name: string) {
  await page.getByRole('button', { name: 'Choose a model' }).click()
  await page.getByRole('textbox', { name: 'Find a model' }).fill(name)
  await page.keyboard.press('Enter')
  await expect(page.getByRole('button', { name: 'Choose a model' })).toContainText(name)
}

export const answer = (page: Page) => page.getByRole('article').last()
export { expect }
