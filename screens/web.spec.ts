import { answer, ask, box, expect, test } from './run'

const globe = 'Web search'

test('the globe is remembered in each chat, and Settings chooses it for new ones', async ({ page, open }) => {
  await open('ollama')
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
