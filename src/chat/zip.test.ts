import { BlobWriter, TextReader, Uint8ArrayReader, ZipWriter } from '@zip.js/zip.js'
import { expect, test } from 'vitest'
import { decode } from './decode'
import { openZip } from './zip'

type What = string | Uint8Array
async function make(files: Record<string, What>, password?: string) {
  const zip = new ZipWriter(new BlobWriter('application/zip'), { password, useWebWorkers: false })
  for (const [name, what] of Object.entries(files)) await zip.add(name, name.endsWith('/') ? undefined : typeof what === 'string' ? new TextReader(what) : new Uint8ArrayReader(what), { directory: name.endsWith('/') })
  return zip.close()
}
const open = (zip: Blob) => openZip(zip, async (_, bytes) => decode(bytes))
const png = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0, 0, 0, 1])

test('words are read, and the rest is named', async () => {
  const found = await open(await make({ 'app/': '', 'app/été.md': '# Été', 'app/empty.py': '', 'app/logo.png': png, 'app/more.zip': png, 'app/wide.txt': new Uint8Array([0xff, 0xfe, 0x61, 0]) }))
  expect(found.files).toEqual([{ name: 'app/été.md', text: '# Été' }, { name: 'app/empty.py', text: '' }, { name: 'app/wide.txt', text: 'a' }])
  expect(found.left).toEqual(['app/logo.png', 'app/more.zip'])
})

test('what tools and computers add by themselves is not read', async () => {
  const found = await open(await make({ 'a.js': 'a', 'node_modules/b/index.js': 'b', 'web/node_modules/c.js': 'c', 'web/node_modules/d.js': 'd', '.git/config': 'e', '.gitignore': 'f', '__MACOSX/._a.js': 'g', '.DS_Store': 'h' }))
  expect(found.files.map((f) => f.name)).toEqual(['a.js', '.gitignore'])
  expect(found.left).toEqual(['node_modules/', 'web/node_modules/', '.git/'])
})

test('one file that is too long is left out, and too many words are refused', async () => {
  const mega = 'a line of words\n'.repeat(65536)
  const found = await open(await make({ 'long.csv': mega.repeat(3), 'short.csv': 'x' }))
  expect(found).toEqual({ files: [{ name: 'short.csv', text: 'x' }], left: ['long.csv'] })
  await expect(open(await make(Object.fromEntries(Array.from({ length: 6 }, (_, n) => [`${n}.txt`, mega]))))).rejects.toEqual({ code: 'zip_too_full' })
})

test('a zip that goes into a folder may be large: what is too much is only named', async () => {
  const mega = 'a line of words\n'.repeat(65536)
  const files = Object.fromEntries(Array.from({ length: 8 }, (_, n) => [`${n}.txt`, mega]))
  const found = await openZip(await make({ ...files, 'z.png': png }), async (_, bytes) => decode(bytes), true)
  expect([found.files.length, found.left]).toEqual([6, ['6.txt', '7.txt', 'z.png']])
})

test('a zip with a password, or one that is damaged, says so', async () => {
  await expect(open(await make({ 'a.txt': 'secret' }, 'tide'))).rejects.toEqual({ code: 'zip_locked' })
  await expect(open(new Blob(['PK not a zip at all']))).rejects.toEqual({ code: 'bad_file' })
  const whole = await make({ 'a.txt': 'a'.repeat(500) })
  await expect(open(whole.slice(0, whole.size - 60))).rejects.toEqual({ code: 'bad_file' })
  // one bad file does not cost the others
  const bytes = new Uint8Array(await (await make({ 'a.txt': 'The tide is high', 'b.txt': 'fine' })).arrayBuffer())
  bytes[45]! ^= 0xff
  expect(await open(new Blob([bytes]))).toEqual({ files: [{ name: 'b.txt', text: 'fine' }], left: ['a.txt'] })
})
