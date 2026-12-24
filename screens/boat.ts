// The pretend GitHub, and a project that works on its repository lino/boat.

import { answer, expect } from './run'
import type { Page } from 'playwright/test'

export const dialog = (page: Page) => page.getByRole('dialog')
export const section = (page: Page) => page.getByRole('region', { name: 'GitHub', exact: true })
export const card = (page: Page) => answer(page).getByRole('region', { name: 'Needs your approval' })
export const uses = (...all: [string, object][]) => `Use: ${all.map(([name, inputs]) => `${name} ${JSON.stringify(inputs)}`).join(' then ')}`

/** Types the code on the pretend GitHub and chooses the repositories there. */
export async function connect(page: Page) {
  await expect(dialog(page).getByRole('status', { name: 'Your code' })).toHaveText('WDJB-MJHT')
  await dialog(page).getByRole('button', { name: 'Copy the code and open GitHub' }).click()
  await expect(dialog(page).getByText('Waiting for you to finish on GitHub')).toBeVisible()
  await expect(dialog(page).getByRole('heading')).toHaveText('Choose your repositories')
  await expect(dialog(page).getByText('None chosen yet.')).toBeVisible()
  await dialog(page).getByRole('button', { name: 'Choose on GitHub' }).click()
  await expect(dialog(page).getByRole('listitem')).toHaveText(['lino/boat', 'lino/pier'])
  await dialog(page).getByRole('button', { name: 'Done' }).click()
}

/** A new project, with GitHub connected. */
export async function project(page: Page) {
  await page.getByRole('navigation').getByRole('button', { name: 'Projects' }).click()
  await page.getByRole('button', { name: 'New project' }).first().click()
  await page.getByRole('textbox', { name: 'Name' }).fill('My boat')
  await page.getByRole('button', { name: 'Create' }).click()
  await section(page).getByRole('button', { name: 'Connect' }).click()
  await connect(page)
}

/** A project with the pretend repository in its folder. */
export async function boat(page: Page) {
  await project(page)
  await section(page).getByRole('button', { name: 'Choose a repository' }).click()
  await dialog(page).getByRole('textbox', { name: 'Find a repository' }).fill('boat')
  await expect(dialog(page).getByRole('radio')).toHaveCount(1)
  await dialog(page).getByRole('radio', { name: 'lino/boat' }).click()
  await expect(dialog(page).getByText('A new folder named “boat” is made there.')).toBeVisible()
  await dialog(page).getByRole('button', { name: 'Choose where it goes' }).click()
  await expect(section(page).getByText('On the main version')).toBeVisible()
}
