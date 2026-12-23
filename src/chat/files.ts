// Getting files ready for a model: pictures made small enough, words taken out of documents.

import { call } from '../host'
import type { FileInfo } from '../types'
import { decode, isPdf, problem } from './decode'

const LIMIT = 20 * 1024 * 1024
/** Larger pictures only cost time: models shrink them anyway. */
const SIDE = 1568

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

async function pdf(f: Blob) {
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

async function zip(f: File) {
  const { openZip } = await import('./zip')
  return { mime: 'application/zip', zip: await openZip(f, async (name, bytes) => (isPdf(name) ? (await pdf(new Blob([bytes]))).text : decode(bytes))) }
}

async function read(f: File) {
  // Windows gives a zip one of several types, or none
  if (/\.zip$/i.test(f.name) || /^application\/(x-)?zip/.test(f.type)) return zip(f)
  if (f.size > LIMIT) throw problem('file_too_big')
  if (f.type.startsWith('image/') && f.type !== 'image/svg+xml') return picture(f)
  if (f.type === 'application/pdf' || isPdf(f.name)) return pdf(f)
  return { mime: 'text/plain', text: decode(new Uint8Array(await f.arrayBuffer())) }
}

export async function addFile(f: File): Promise<FileInfo> {
  return call<FileInfo>('add_file', { name: f.name || 'picture.png', size: f.size, ...(await read(f)) })
}
