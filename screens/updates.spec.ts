import { test, expect } from './run'

test('updates are manual, confirm the version and recover from a failed backup', async ({ page, open }) => {
  let checks = 0
  const requests: unknown[] = []
  await page.route('**/api/shell/check_update', async (route) => {
    checks++
    if (checks === 1) return route.fulfill({ status: 503, json: { code: 'update_network' } })
    return route.fulfill({ json: checks === 2 ? null : { version: '2.0.0', size: 8000000 } })
  })
  await page.route('**/api/shell/install_update', async (route) => {
    requests.push(route.request().postDataJSON())
    await route.fulfill({ status: 409, json: { code: 'update_backup' } })
  })
  await open('')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('Settings').click()
  const check = button('Check for updates')
  await expect(check).toBeVisible()
  expect(checks).toBe(0)
  await check.click()
  await expect(page.getByText(/Could not reach GitHub/)).toBeVisible()
  await check.click()
  await expect(page.getByText('Prometheus is up to date.')).toBeVisible()
  await check.click()
  await expect(page.getByText('Version 2.0.0 is available · 8.0 MB')).toBeVisible()
  await button('Update now').click()
  await expect(page.getByRole('dialog')).toContainText('unsigned')
  await button('Cancel').click()
  expect(requests).toEqual([])
  await button('Update now').click()
  await button('Download and install').click()
  await expect(page.getByText(/backup could not be verified/)).toBeVisible()
  await expect(check).toBeEnabled()
  expect(requests).toEqual([{ version: '2.0.0' }])
})
