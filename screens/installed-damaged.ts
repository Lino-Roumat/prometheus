// The installed app was opened on damaged data. Chooses to start fresh there, and checks that the app comes back empty.

import { installedApp } from './installed.ts'

const wait = (ms: number) => new Promise((ok) => setTimeout(ok, ms))

const app = await installedApp()
await app.getByRole('heading', { name: 'Your data can’t be opened' }).waitFor()
await app.getByRole('button', { name: 'Start fresh', exact: true }).click()
await app.getByRole('dialog').getByRole('button', { name: 'Start fresh', exact: true }).click()

const until = Date.now() + 90_000
let back = false
while (!back && Date.now() < until) {
  await wait(1000)
  // it closes and opens again meanwhile, so nobody may answer for a moment
  back = await installedApp().then((page) => page.getByRole('navigation', { name: 'Main' }).isVisible()).catch(() => false)
}
console.log(back ? 'Started fresh' : 'It did not come back')
process.exit(back ? 0 : 1)
