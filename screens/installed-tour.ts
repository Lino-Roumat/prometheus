// The first start of the installed app after an update: the tour of the new version begins by itself, and ends.

import { installedApp } from './installed.ts'

const app = await installedApp()
const tour = app.getByRole('dialog', { name: 'What’s new' })
const button = (name: string) => tour.getByRole('button', { name, exact: true })
await tour.waitFor({ timeout: 15_000 })
let stops = 1
for (; await button('Next').count(); stops++) await button('Next').click()
await button('Done').click()
await tour.waitFor({ state: 'detached' })
console.log(`The tour has ${stops} stops`)
process.exit(0)
