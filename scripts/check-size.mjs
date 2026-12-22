// Keeps files small enough to read in one go. When this fails, split the file; do not raise the limit.
import { execSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'

const LIMIT = 400
const files = execSync('git ls-files --cached --others --exclude-standard', { encoding: 'utf8' }).split('\n')
const long = files
  .filter((f) => /\.(ts|tsx|css|rs|sql|mjs)$/.test(f) && existsSync(f))
  .map((f) => [f, readFileSync(f, 'utf8').split('\n').length])
  .filter(([, n]) => n > LIMIT)
for (const [f, n] of long) console.error(`${f} has ${n} lines, the limit is ${LIMIT}`)
process.exit(long.length ? 1 : 0)
