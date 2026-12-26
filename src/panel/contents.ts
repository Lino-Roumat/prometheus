// What a chat holds besides its words: the files the person added, and the files a model changed.

import type { Changes, FileInfo, Message } from '../types'

/** One time a file was changed. */
export interface Change {
  messageId: string
  kind: Changes['changes'][number]['kind']
  /** The answer is done with the file, so it can be opened. */
  there: boolean
}
export interface ChangedFile {
  path: string
  times: Change[]
}

export interface Contents {
  questions: Message[]
  files: FileInfo[]
  changed: ChangedFile[]
}

const isGit = (path: string) => path === '.git' || path.endsWith('/.git')

/** The newest comes first, except for the questions, which are read from the top like the chat. */
export function contentsOf(messages: Message[], running: string | null): Contents {
  const files = new Map<string, FileInfo>()
  const changed = new Map<string, ChangedFile>()
  for (const m of messages) {
    // something a model made stands in the list of these
    for (const f of m.files) if (!f.link?.creation) files.set(f.id, f)
    const c = m.changes
    if (!c || m.id === running || c.state === 'undone' || c.state === 'bringingBack') continue
    for (const { path, kind } of c.changes) {
      if (isGit(path)) continue
      const times = changed.get(path)?.times ?? []
      // put back at the end, because it was just changed
      changed.delete(path)
      changed.set(path, { path, times: [...times, { messageId: m.id, kind, there: c.state === 'done' }] })
    }
  }
  return { questions: messages.filter((m) => m.role === 'user' && m.writtenBy !== 'answers'), files: [...files.values()].reverse(), changed: [...changed.values()].reverse() }
}

/** What happened to a file in the whole chat. */
export function kindOf(f: ChangedFile): Change['kind'] {
  const last = f.times.at(-1)!.kind
  return last === 'changed' && f.times.some((t) => t.kind === 'new') ? 'new' : last
}
