// Turns on running programs in the installed app, the way its switch does. The fence tries to get out by
// itself before it says that it is on, see fence/src/windows/check.rs.

import { installedApp } from './installed.ts'

const app = await installedApp()
const programs = (args: object) => app.evaluate((a) => (window as any).__TAURI_INTERNALS__.invoke('programs', a), args)

const before = await programs({})
const on = await programs({ turn: true })
console.log({ before, on })
process.exit(before === false && on === true ? 0 : 1)
