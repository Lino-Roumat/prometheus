// Stops a release whose version numbers differ or whose notes are missing. Prints version=1.1.0.
import { existsSync, readFileSync } from 'node:fs'

const json = (path) => JSON.parse(readFileSync(path, 'utf8')).version
const version = json('package.json')
const others = {
  'package-lock.json': json('package-lock.json'),
  'src-tauri/tauri.conf.json': json('src-tauri/tauri.conf.json'),
  'Cargo.toml': readFileSync('Cargo.toml', 'utf8').match(/^version = "(.+)"$/m)?.[1],
}

const problems = Object.entries(others)
  .filter(([, v]) => v !== version)
  .map(([path, v]) => `${path} says ${v}, package.json says ${version}`)
if (!/^\d+\.\d+\.\d+$/.test(version)) problems.push(`"${version}" is not a version like 1.1.0`)
if (!existsSync(`releases/v${version}.md`)) problems.push(`releases/v${version}.md is missing`)

for (const problem of problems) console.error(problem)
if (problems.length) process.exit(1)
console.log(`version=${version}`)
