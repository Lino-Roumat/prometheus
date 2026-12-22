// Getting files ready for a model: pictures made small enough, words taken out of documents.

import { call } from '../host'
import type { FileInfo, Problem } from '../types'

const LIMIT = 20 * 1024 * 1024
/** Larger pictures only cost time: models shrink them anyway. */
const SIDE = 1568

const problem = (code: string): Problem => ({ code })

async function base64(b: Blob): Promise<string> {
  const url = await new Promise<string>((ok, no) => {
    const r = new FileReader()
    r.onload = () => ok(r.result as string)
    r.onerror = () => no(problem('bad_file'))
    r.readAsDataURL(b)
  })
  return url.slice(url.indexOf(',') + 1)
}

async function picture(f: File) {
  const image = await createImageBitmap(f).catch(() => null)
  if (!image) throw problem('bad_file')
  const scale = Math.min(1, SIDE / Math.max(image.width, image.height))
  if (scale === 1 && ['image/png', 'image/jpeg'].includes(f.type)) return { mime: f.type, data: await base64(f) }
  const canvas = new OffscreenCanvas(Math.max(1, Math.round(image.width * scale)), Math.max(1, Math.round(image.height * scale)))
  canvas.getContext('2d')!.drawImage(image, 0, 0, canvas.width, canvas.height)
  const mime = f.type === 'image/jpeg' ? 'image/jpeg' : 'image/png'
  return { mime, data: await base64(await canvas.convertToBlob({ type: mime, quality: 0.9 })) }
}

async function pdf(f: File) {
  const [lib, worker] = await Promise.all([import('pdfjs-dist'), import('pdfjs-dist/build/pdf.worker.min.mjs?url')])
  lib.GlobalWorkerOptions.workerSrc = worker.default
  const task = lib.getDocument({ data: await f.arrayBuffer() })
  try {
    const doc = await task.promise.catch(() => { throw problem('bad_file') })
    const pages: string[] = []
    for (let n = 1; n <= doc.numPages; n++) {
      const { items } = await (await doc.getPage(n)).getTextContent()
      pages.push(items.map((i) => ('str' in i ? i.str + (i.hasEOL ? '\n' : '') : '')).join(''))
    }
    const text = pages.map((p, n) => `[Page ${n + 1}]\n${p.trim()}`).join('\n\n')
    if (!pages.join('').trim()) throw problem('pdf_no_text')
    return { mime: 'application/pdf', text }
  } finally {
    void task.destroy()
  }
}

async function words(f: File) {
  const bytes = new Uint8Array(await f.arrayBuffer())
  const wide = (bytes[0] === 0xff && bytes[1] === 0xfe && 'utf-16le') || (bytes[0] === 0xfe && bytes[1] === 0xff && 'utf-16be')
  if (!wide && bytes.subarray(0, 8000).includes(0)) throw problem('not_text')
  try {
    return { mime: 'text/plain', text: new TextDecoder(wide || 'utf-8', { fatal: true }).decode(bytes) }
  } catch {
    // older Windows files
    return { mime: 'text/plain', text: new TextDecoder('windows-1252').decode(bytes) }
  }
}

export async function addFile(f: File): Promise<FileInfo> {
  if (f.size > LIMIT) throw problem('file_too_big')
  const image = f.type.startsWith('image/') && f.type !== 'image/svg+xml'
  const content = image ? await picture(f) : f.type === 'application/pdf' || /\.pdf$/i.test(f.name) ? await pdf(f) : await words(f)
  return call<FileInfo>('add_file', { name: f.name || 'picture.png', size: f.size, ...content })
}
