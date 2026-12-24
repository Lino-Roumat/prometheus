import { TextReader, Uint8ArrayReader, Uint8ArrayWriter, ZipWriter } from '@zip.js/zip.js'
import type { Page } from 'playwright/test'
import { pdf } from './pdf'
import { answer, ask, box, expect, test } from './run'

async function zip(files: Record<string, string | Buffer | null>, password?: string): Promise<Buffer> {
  const out = new ZipWriter(new Uint8ArrayWriter(), { password, useWebWorkers: false })
  // null is a picture, or anything else without words
  for (const [name, what] of Object.entries(files)) await out.add(name, typeof what === 'string' ? new TextReader(what) : new Uint8ArrayReader(what ?? new Uint8Array(9)))
  return Buffer.from(await out.close())
}

/** Lets a file go over a part of the window, as from a folder of Windows. */
async function drop(page: Page, onto: string, name: string, bytes: Buffer) {
  const files = await page.evaluateHandle(([name, data]) => {
    const all = new DataTransfer()
    all.items.add(new File([Uint8Array.from(atob(data!), (c) => c.charCodeAt(0))], name!, { type: 'application/x-zip-compressed' }))
    return all
  }, [name, bytes.toString('base64')])
  await page.dispatchEvent(onto, 'dragover', { dataTransfer: files })
  await expect(page.locator('[data-over=true]')).toHaveCount(1)
  await page.dispatchEvent(onto, 'drop', { dataTransfer: files })
  await expect(page.locator('[data-over=true]')).toHaveCount(0)
}

test('a zip dropped anywhere is read, and the panel shows what is in it', async ({ page, open }) => {
  await open('ollama')
  await drop(page, 'h1', 'boat.zip', await zip({ 'boat/README.md': '# The boat\n\nIt floats.', 'boat/src/sail.js': 'const wind = 12', 'boat/logo.png': null, 'boat/.env': 'KEY=1' }))
  await expect(page.locator('.composer .chip')).toHaveText('boat.zip2 of 4 files')
  await ask(page, 'what is in it?')
  await expect(answer(page)).toContainText('const wind = 12')
  await expect(answer(page)).not.toContainText('KEY=1')
  await expect(page.locator('.question .chip')).toHaveText('boat.zip2 of 4 files')

  await page.getByRole('button', { name: 'Open side panel' }).click()
  const panel = page.getByRole('complementary', { name: 'Side panel' })
  await panel.getByRole('button', { name: 'boat.zip' }).click()
  await expect(panel.getByRole('region', { name: 'Files it can read' }).getByRole('button')).toHaveText(['README.mdboat', 'sail.jsboat/src'])
  await expect(panel.getByRole('region', { name: 'Files it can’t read' })).toContainText('boat/logo.png')
  await expect(panel.getByRole('region', { name: 'Left out, because they may hold passwords' })).toContainText('boat/.env')
  await panel.getByRole('button', { name: 'README.md' }).click()
  await expect(panel.getByRole('heading', { name: 'The boat' })).toBeVisible()
  await panel.getByRole('button', { name: 'All files' }).click()
  await panel.getByRole('button', { name: 'sail.js' }).click()
  await expect(panel.getByText('const wind = 12')).toBeVisible()
})

test('a zip longer than the model’s memory is read in part, and that is said', async ({ page, open }) => {
  await open('ollama')
  const line = 'A line about the sea and its tides.\n'
  await page.locator('input[type=file]').setInputFiles({ name: 'sea.zip', mimeType: '', buffer: await zip({ 'one.txt': line.repeat(9000), 'two.txt': `${line.repeat(9000)}The keeper is Maren.` }) })
  await expect(page.locator('.composer .chip')).toHaveText('sea.zip2 files')
  await ask(page, 'who is the keeper?')
  await expect(answer(page).getByText(/^What you added is longer than the model’s memory/)).toBeVisible()
  await expect(answer(page)).toContainText('The keeper is Maren.')
})

test('a project takes a zip where its files are, and the message box takes it elsewhere', async ({ page, open }) => {
  await open('ollama')
  await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: 'Projects', exact: true }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('dialog').getByLabel('Name').fill('Harbour')
  await page.getByRole('dialog').getByRole('button', { name: 'Create' }).click()
  const bytes = await zip({ 'plan.pdf': pdf('Two piers and a crane'), 'map.png': null })
  await drop(page, 'section[aria-label=Files] h2', 'plans.zip', bytes)
  await expect(page.locator('section[aria-label=Files] li')).toHaveText('plans.zip1 of 2 files')
  await expect(page.locator('.composer .chip')).toHaveCount(0)
  await drop(page, 'h1', 'plans.zip', bytes)
  await expect(page.locator('.composer .chip')).toHaveCount(1)
  await expect(page.locator('section[aria-label=Files] li')).toHaveCount(1)
  await ask(page, 'what is planned?')
  await expect(answer(page)).toContainText('Two piers and a crane')
})

test('a zip that can’t be read says why, and the message stays', async ({ page, open }) => {
  await open('ollama')
  await box(page).fill('look at this')
  const why = page.getByRole('alert')
  await drop(page, 'h1', 'locked.zip', await zip({ 'a.txt': 'a' }, 'tide'))
  await expect(why).toContainText('This zip has a password')
  await drop(page, 'h1', 'pictures.zip', await zip({ 'a.png': null }))
  await expect(why).toContainText('No file in this zip holds words')
  await drop(page, 'h1', 'broken.zip', Buffer.from('PK nothing here'))
  await expect(why).toContainText('This file can’t be read')
  await expect(box(page)).toHaveValue('look at this')
  await expect(page.locator('.composer .chip')).toHaveCount(0)
})

test('in a project with a folder, a zip can be unpacked with everything in it, and undone', async ({ page, open }) => {
  await open('strata')
  await page.getByRole('navigation').getByRole('button', { name: 'Projects' }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('textbox', { name: 'Name' }).fill('Boat')
  await page.getByRole('button', { name: 'Create' }).click()
  await page.getByRole('button', { name: 'Choose a folder' }).click()
  await expect(page.locator('.folder-path')).toContainText('Boat')
  // pictures alone are worth something here
  await page.locator('.composer input[type=file]').setInputFiles({ name: 'art.zip', mimeType: '', buffer: await zip({ 'art/ship.png': null, 'art/sea.png': null }) })
  await expect(page.locator('.composer .chip')).toContainText('art.zip')
  await ask(page, 'Use: unpack_zip {"zip":"art.zip","folder":"pictures"}')
  const changed = answer(page).getByRole('region', { name: 'What changed' })
  await expect(changed.getByRole('listitem')).toHaveText([/pictures\/art\/sea\.png|pictures\/sea\.png/, /ship\.png/], { timeout: 15_000 })
  await answer(page).getByRole('button', { name: /Worked for/ }).click()
  await expect(answer(page).locator('.steps')).toContainText('Unpacked art.zip')
  await changed.getByRole('button', { name: 'Undo all changes' }).click()
  await expect(answer(page).getByText('All changes undone.')).toBeVisible()
})
