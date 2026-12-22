import { answer, ask, box, expect, pickModel, test } from './run'

const globe = 'Web search'

test('the globe is remembered in each chat, and Settings chooses it for new ones', async ({ page, open }) => {
  await open('ollama')
  await pickModel(page, 'qwen3:8b')
  const button = page.getByRole('button', { name: globe })
  await expect(button).toHaveAttribute('aria-pressed', 'true')
  await button.click()
  await expect(button).toHaveAttribute('title', 'Web search is off')
  await ask(page, 'hello')
  await expect(answer(page)).toContainText('You said: hello')
  await expect(button).toHaveAttribute('aria-pressed', 'false')

  await page.getByRole('button', { name: 'New chat' }).first().click()
  await expect(button).toHaveAttribute('aria-pressed', 'true')

  await page.getByRole('button', { name: 'Settings' }).click()
  const web = page.getByRole('region', { name: globe })
  await expect(web).toContainText('100 of 100 today')
  await web.getByRole('switch', { name: 'On in new chats' }).click()
  await page.getByRole('button', { name: 'New chat' }).first().click()
  await expect(button).toHaveAttribute('aria-pressed', 'false')
  await expect(box(page)).toBeVisible()
})

const search = (words: string) => `web_search {"query":"${words}"}`

test('a search is shown, and its sources stand under the answer and open in the browser', async ({ page, open, request }) => {
  const address = await open('ollama')
  await pickModel(page, 'qwen3:8b')
  await ask(page, `Use: ${search('sluggish tides')} then read_page {"page":"2"}`)
  await expect(answer(page).getByRole('status')).toHaveText('Searching the web')
  await expect(answer(page).locator('.steps').getByText('Searching for “sluggish tides”')).toBeVisible()

  await expect(answer(page).getByText('Worked for')).toBeVisible({ timeout: 15_000 })
  await answer(page).getByRole('button', { name: /Worked for/ }).click()
  const steps = answer(page).locator('.steps')
  await steps.getByRole('button', { name: 'Searched for “sluggish tides”, 3 sources' }).click()
  await expect(steps.getByRole('link', { name: 'All about sluggish tides' })).toBeVisible()
  await expect(steps.getByText('Read news.example.org')).toBeVisible()

  const sources = answer(page).getByRole('region', { name: 'Sources' })
  await expect(sources.getByRole('listitem')).toHaveCount(3)
  await expect(answer(page).locator('.markdown a.cite').first()).toHaveText('1')
  await answer(page).locator('.markdown a.cite').first().click()
  await sources.getByRole('link', { name: 'News: sluggish tides' }).click()
  const log = await (await request.get(`${address}/api/shell/log`)).json()
  expect(JSON.stringify(log)).toContain('https://www.example.com/sluggish-tides')
  expect(JSON.stringify(log)).toContain('https://news.example.org/sluggish-tides')

  // a later answer counts its sources from 1 again, and the chat looks the same when opened again
  await ask(page, `Use: ${search('moon')}`)
  await expect(answer(page).getByRole('region', { name: 'Sources' }).getByRole('listitem').first()).toContainText('1All about moon')
  await page.getByRole('button', { name: 'Settings' }).click()
  await expect(page.getByRole('region', { name: globe })).toContainText('98 of 100 today')
  await page.getByRole('navigation').getByRole('button', { name: 'Softer water waves', exact: true }).click()
  await expect(page.getByRole('region', { name: 'Sources' })).toHaveCount(2)
})

test('it says when the free searches are used up, and which models cannot search', async ({ page, open }) => {
  await open('ollama')
  await pickModel(page, 'qwen3:8b')
  await ask(page, `Use: ${search('used up')}`)
  await expect(answer(page).getByText('The free searches are used up for now', { exact: false }).first()).toBeVisible()
  await expect(answer(page).getByRole('region', { name: 'Sources' })).toHaveCount(0)
  await pickModel(page, 'gemma3')
  const button = page.getByRole('button', { name: globe })
  await expect(button).toBeDisabled()
  await expect(button).toHaveAttribute('title', 'This model can’t search the web')
})
