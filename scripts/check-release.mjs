// Stops a release whose tag, version numbers and notes do not belong together.
import { existsSync, readFileSync } from 'node:fs'

const tag = process.argv[2] ?? ''
const version = tag.replace(/^v/, '')
const json = (path) => JSON.parse(readFileSync(path, 'utf8')).version
const found = {
  'package.json': json('package.json'),
  'package-lock.json': json('package-lock.json'),
  'src-tauri/tauri.conf.json': json('src-tauri/tauri.conf.json'),
  'Cargo.toml': readFileSync('Cargo.toml', 'utf8').match(/^version = "(.+)"$/m)?.[1],
}

const problems = Object.entries(found)
  .filter(([, v]) => v !== version)
  .map(([path, v]) => `${path} says ${v}, the tag says ${tag}`)
if (!/^v\d+\.\d+\.\d+$/.test(tag)) problems.push(`"${tag}" is not a tag like v1.2.0`)
if (!existsSync(`releases/${tag}.md`)) problems.push(`releases/${tag}.md is missing`)

for (const problem of problems) console.error(problem)
process.exit(problems.length ? 1 : 0)
