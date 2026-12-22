// Keeps files small enough to read in one go, and their names different enough for Windows.
// When a file is too long, split it; do not raise the limit.
import { execSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'

const LIMIT = 400
const files = execSync('git ls-files --cached --others --exclude-standard', { encoding: 'utf8' }).split('\n')
const long = files
  .filter((f) => /\.(ts|tsx|css|rs|sql|mjs)$/.test(f) && existsSync(f))
  .map((f) => [f, readFileSync(f, 'utf8').split('\n').length])
  .filter(([, n]) => n > LIMIT)
for (const [f, n] of long) console.error(`${f} has ${n} lines, the limit is ${LIMIT}`)
// Windows takes Sources.tsx and sources.ts for the same import
const bare = (f) => f.replace(/\.\w+$/, '')
const parts = files.filter((f) => /\.tsx?$/.test(f) && existsSync(f))
const clash = parts.filter((f) => parts.some((o) => bare(o) !== bare(f) && bare(o).toLowerCase() === bare(f).toLowerCase()))
for (const f of clash) console.error(`${f} differs from another file only in capital letters`)
process.exit(long.length || clash.length ? 1 : 0)
