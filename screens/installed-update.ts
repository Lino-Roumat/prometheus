// Saves something in the installed app ("write"), or checks that it is still there after an update ("read").

import { installedApp } from './installed.ts'

const app = await installedApp()
const call = (name: string, args: object) => app.evaluate(([n, a]) => (window as any).__TAURI_INTERNALS__.invoke('call', { name: n, args: a }), [name, args] as const)
const kept = { name: 'Kept through the update', instructions: 'Stay here.' }

if (process.argv[2] === 'write') await call('save_project', kept)
const { projects } = await call('start', {})
const found = projects.filter((p: typeof kept) => p.name === kept.name && p.instructions === kept.instructions).length
console.log(`${found} saved`)
process.exit(found === 1 ? 0 : 1)
