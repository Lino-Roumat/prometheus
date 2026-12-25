import { answer, ask, expect, pickModel, test } from './run'

test('steps are shown while the model works and fold away afterwards', async ({ page, open }) => {
  await open('strata,tool')
  await ask(page, 'Use: look_up {"word":"tides"} + look_up {"word":"missing"} then look_up {"word":"slow"}')
  const steps = answer(page).locator('.steps')
  await expect(answer(page).getByRole('status')).toHaveText('slow')
  await expect(steps.getByRole('button', { name: 'tides' })).toBeVisible()
  await expect(steps.getByText('Let me look.')).toHaveCount(2)
  await expect(answer(page).locator('.markdown')).toHaveCount(0)

  // the same steps are there when the chat is opened again halfway
  await page.getByRole('button', { name: 'Settings' }).click()
  await page.getByRole('navigation').getByRole('button', { name: /^Use:/ }).click()
  await expect(answer(page).getByRole('status')).toHaveText('slow')
  await steps.getByRole('button', { name: 'tides' }).click()
  await expect(steps.getByText('Found tides')).toBeVisible()

  await expect(answer(page).getByText('Worked for')).toBeVisible({ timeout: 15_000 })
  await expect(answer(page).locator('.markdown')).toHaveText('I found: all about tides No such word. all about slow')
  await expect(steps).toHaveCount(0)
  await answer(page).getByRole('button', { name: /Worked for/ }).click()
  await steps.getByRole('button', { name: 'missing' }).click()
  await expect(steps.getByText('Not found')).toBeVisible()
  // in the order it happened: what it thought, what it said, what it did
  const thought = 'The person wants a clear answer. I will keep it short.'
  await expect(steps).toHaveText([thought, 'Let me look.', 'tides', 'missing', 'Not found', thought, 'Let me look.', 'slow', thought].join(''))
})

test('stopping stops the step', async ({ page, open }) => {
  await open('ollama,tool')
  await pickModel(page, 'qwen3:8b')
  await ask(page, 'Use: look_up {"word":"slow"}')
  await expect(answer(page).getByRole('status')).toHaveText('slow')
  await page.getByRole('button', { name: 'Stop', exact: true }).click()
  await expect(answer(page).getByText('Stopped')).toBeVisible()
  await answer(page).getByRole('button', { name: /Stopped/ }).click()
  await expect(answer(page).locator('.steps').getByText('slow, stopped')).toBeVisible()
})
