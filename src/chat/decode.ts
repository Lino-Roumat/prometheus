// Turning the bytes of a file into words.

import type { Problem } from '../types'

export const problem = (code: string): Problem => ({ code })
export const isPdf = (name: string) => /\.pdf$/i.test(name)

const wide = (b: Uint8Array) => (b[0] === 0xff && b[1] === 0xfe && 'utf-16le') || (b[0] === 0xfe && b[1] === 0xff && 'utf-16be')

/** Text never holds a zero, except when each letter takes two bytes, and then it says so at its start. */
export const holdsWords = (start: Uint8Array) => !!wide(start) || !start.subarray(0, 8000).includes(0)

export function decode(bytes: Uint8Array): string {
  if (!holdsWords(bytes)) throw problem('not_text')
  try {
    return new TextDecoder(wide(bytes) || 'utf-8', { fatal: true }).decode(bytes)
  } catch {
    // older Windows files
    return new TextDecoder('windows-1252').decode(bytes)
  }
}
