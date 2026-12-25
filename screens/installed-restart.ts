// An update of the installed app. "press" writes something without sending it, then presses the button of the
// version that is ready. "ask" does the same without the button: the screen only hears that the app closes, as when
// a phone asks for it. "went" checks that the app came back and says so. With "back", what was written must be
// there too.

import { installedApp } from './installed.ts'

const app = await installedApp()
const box = app.getByRole('textbox', { name: 'Your message' })
const words = 'Written before the update'

if (process.argv[2] === 'press') {
  await box.fill(words)
  await app.getByRole('button', { name: 'Restart to update', exact: true }).click({ timeout: 15_000 })
  console.log('Pressed the button')
  process.exit(0)
}
if (process.argv[2] === 'ask') {
  await app.getByRole('button', { name: 'Restart to update', exact: true }).waitFor({ timeout: 15_000 })
  await box.fill(words)
  // the answer gets here before the app is gone
  await app.evaluate(() => (window as any).__TAURI_INTERNALS__.invoke('call', { name: 'install_update', args: {} }))
  console.log('The app said that it closes')
  process.exit(0)
}
await app.getByRole('status').filter({ hasText: 'Prometheus is now version' }).waitFor({ timeout: 15_000 })
if (process.argv[3] === 'back' && (await box.inputValue()) !== words) throw new Error('What was written before the update is gone')
// the next one waits for the button
await app.evaluate(() => (window as any).__TAURI_INTERNALS__.invoke('call', { name: 'set', args: { key: 'updates', value: false } }))
console.log('The app says that it was updated')
process.exit(0)
