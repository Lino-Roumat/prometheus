// A local, provider-independent comparison. The evaluator reads plain text only.
// Keep the prompts, initial files and scoring rules identical across agents.
import assert from 'node:assert/strict'
import { mkdtempSync, lstatSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createInterface } from 'node:readline/promises'

const defaults = 'export const pageSize = 20\nexport const retries = 2\n'
const config = 'export const preview = { timeout: 500 }\nexport const publish = { timeout: 500 }\n'
const rows = Array.from({ length: 950 }, (_, i) => `product-${i + 1},${'x'.repeat(260)},${i === 918 ? 'retired' : 'active'}\n`).join('')
const tasks = [
  {
    name: 'multi-file',
    prompt: 'Change the default page size from 20 to 40 in the code and its documentation. Keep retries, the archive and all other text unchanged.',
    input: { 'defaults.js': defaults, 'guide.md': 'Page size defaults to 20.\nRetries default to 2.\n', 'archive.md': 'Page size defaults to 20.\n' },
    expected: { 'defaults.js': defaults.replace('20', '40'), 'guide.md': 'Page size defaults to 40.\nRetries default to 2.\n' },
  },
  {
    name: 'precise-edit',
    prompt: 'Change only the publish timeout to 900 in config.js. Preserve the preview timeout, formatting and all other files.',
    input: { 'config.js': config, 'legacy.js': config },
    expected: { 'config.js': config.replace('publish = { timeout: 500', 'publish = { timeout: 900') },
  },
  {
    name: 'long-search',
    prompt: 'Find the only row ending in retired in stock.csv. Create retired.txt with just its product ID and one newline. Leave stock.csv alone.',
    input: { 'stock.csv': rows },
    expected: { 'retired.txt': 'product-919\n' },
  },
  {
    name: 'trace-imports',
    prompt: 'Follow the import in main.js to the live fee module. Change only the rate there from 0.1 to 0.2. Keep the example and all other text unchanged.',
    input: { 'main.js': "import { rate } from './fees.js'\nexport const fee = n => n * rate\n", 'fees.js': 'export const rate = 0.1\n', 'fees.example.js': 'export const rate = 0.1\n' },
    expected: { 'fees.js': 'export const rate = 0.2\n' },
  },
]

function prepare(task) {
  const folder = mkdtempSync(join(tmpdir(), 'prometheus-bench-'))
  for (const [file, text] of Object.entries(task.input)) writeFileSync(join(folder, file), text)
  return folder
}

function score(folder, task) {
  if (!lstatSync(folder).isDirectory()) throw Error('The task folder was replaced')
  const files = readdirSync(folder)
  const correct = ([name, text]) => {
    if (!files.includes(name)) return false
    const path = join(folder, name)
    const stat = lstatSync(path)
    return stat.isFile() && stat.size < 1_000_000 && readFileSync(path, 'utf8').replaceAll('\r\n', '\n') === text
  }
  const expected = Object.entries(task.expected)
  const unchanged = Object.entries(task.input).filter(([name]) => !Object.hasOwn(task.expected, name))
  const extra = files.filter((f) => !Object.hasOwn(task.input, f) && !Object.hasOwn(task.expected, f))
  const targets = expected.filter(correct).length
  const preserved = unchanged.every(correct) && !extra.length
  return { task: task.name, targets, required: expected.length, preserved, passed: targets === expected.length && preserved }
}

function selfTest() {
  for (const task of tasks) {
    const folder = prepare(task)
    assert.equal(score(folder, task).passed, false)
    for (const [name, text] of Object.entries(task.expected)) writeFileSync(join(folder, name), text)
    assert.equal(score(folder, task).passed, true)
    writeFileSync(join(folder, 'unrelated.txt'), 'unwanted change')
    assert.equal(score(folder, task).passed, false)
  }
  console.log('All four scoring fixtures passed baseline, correct and unrelated-change checks.')
}

const version = 1
async function benchmark(agent, model) {
  if (!agent || !model) throw Error('Provide the agent version and the exact model and settings. See scripts/agent-bench.md.')
  const input = createInterface({ input: process.stdin, output: process.stdout })
  const results = []
  try {
    for (const task of tasks) {
      const folder = prepare(task)
      console.log('\nOpen only this folder in a fresh chat', folder, '\n\n' + task.prompt)
      await input.question('\nCopy the prompt, then press Enter just before sending it. ')
      const start = performance.now()
      await input.question('Press Enter as soon as the agent finishes or reaches the time limit. ')
      const seconds = Math.round((performance.now() - start) / 100) / 10
      const result = score(folder, task)
      results.push({ ...result, seconds, passed: result.passed && seconds <= 300 })
      console.table(results.slice(-1))
    }
    const report = join(process.cwd(), 'agent-bench-' + Date.now() + '.json')
    writeFileSync(report, JSON.stringify({ version, agent, model, results }, null, 2), { flag: 'wx' })
    console.log('Results saved in', report)
  } finally {
    input.close()
  }
}

function compare(files) {
  const reports = files.map((name) => JSON.parse(readFileSync(name, 'utf8')))
  if (reports.length < 2) throw Error('Give at least two report paths')
  console.table(reports.map(({ agent, model, results, version: format }) => {
    assert.equal(format, version)
    assert.equal(model, reports[0].model, 'Use the same model and settings in every run')
    assert.deepEqual(results.map((r) => r.task), tasks.map((t) => t.name))
    return {
      agent, model, completed: results.filter((r) => r.passed).length,
      correctFiles: results.reduce((sum, r) => sum + r.targets, 0),
      unintendedChanges: results.filter((r) => !r.preserved).length,
      totalSeconds: Math.round(results.reduce((sum, r) => sum + r.seconds, 0)),
    }
  }))
}

const [mode, ...args] = process.argv.slice(2)
if (mode === '--self-test') selfTest()
else if (mode === '--compare') compare(args)
else await benchmark(mode, args[0])
