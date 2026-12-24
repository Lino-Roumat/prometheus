import type { FileInfo } from '../types'

export interface Draft {
  words: string
  files: FileInfo[]
}

/** What was typed in each chat and not sent yet. */
export const drafts = new Map<string, Draft>()
export const EMPTY: Draft = { words: '', files: [] }

/** The words of all of them. Files that were not sent are thrown away when Prometheus closes. */
export const unsentWords = (): Record<string, string> => Object.fromEntries([...drafts].filter(([, d]) => d.words.trim()).map(([id, d]) => [id, d.words]))

export function putBack(words: Record<string, string>) {
  for (const [id, w] of Object.entries(words)) drafts.set(id, { words: w, files: [] })
}
