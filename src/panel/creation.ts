// What a creation says from inside its seal, and what is kept of it. Nothing it says is believed further than its shape.

import { useEffect, useRef, useState, type RefObject } from 'react'
import { call } from '../host'
import { attempt } from '../store'
import { asPointed, type Pointed } from './pointed'

export type Kept = Record<string, string>
export interface Trouble { words: string; line: number; own: boolean }
interface Said { point?: unknown; keep?: unknown; trouble?: unknown; line?: unknown; own?: unknown; blocked?: unknown }

const isChanges = (v: unknown): v is Record<string, string | null> =>
  !!v && typeof v === 'object' && !Array.isArray(v) && Object.values(v).every((x) => x === null || typeof x === 'string')

/** Writes of all creations go one after the other, so an older one never ends up on top. */
let writing: Promise<unknown> = Promise.resolve()
/** What came in since the last write. A game may keep something many times a second, and the disk should rest between. */
const waiting = new Map<string, Record<string, string | null>>()
let rest: Promise<unknown> = Promise.resolve()

function keep(id: string, changes: Record<string, string | null>) {
  const before = waiting.get(id)
  if (before) return void Object.assign(before, changes)
  waiting.set(id, { ...changes })
  writing = writing.then(async () => {
    await rest
    const all = waiting.get(id)
    waiting.delete(id)
    if (all) await attempt(call('creation_keep', { id, changes: all }))
    rest = new Promise((done) => setTimeout(done, 250))
  })
}
function forget(id: string) {
  waiting.delete(id)
  writing = writing.then(() => attempt(call('creation_forget', { id })))
}

/** What the person did in it, on its way in and out, what goes wrong in it, and what they point at in it. */
export function useCreation(id: string, frame: RefObject<HTMLIFrameElement | null>, onPoint?: (parts: Pointed[] | null) => void) {
  const [kept, setKept] = useState<Kept | null>(null)
  const [keeps, setKeeps] = useState(false)
  const [trouble, setTrouble] = useState<Trouble | null>(null)
  const [blocked, setBlocked] = useState(false)
  const here = useRef(true)
  const point = useRef(onPoint)
  point.current = onPoint

  const read = async () => {
    await writing
    const all = await attempt(call<Kept>('creation_kept', { id }))
    if (!here.current) return
    setKept(all ?? {})
    setKeeps(!!all && Object.keys(all).length > 0)
  }
  useEffect(() => {
    here.current = true
    void read()
    const hear = (e: MessageEvent) => {
      if (!frame.current || e.source !== frame.current.contentWindow) return
      const said: Said | undefined = (e.data as { creation?: Said } | null)?.creation
      if (!said || typeof said !== 'object') return
      if (isChanges(said.keep)) {
        setKeeps(true)
        keep(id, said.keep)
      }
      if (typeof said.trouble === 'string') {
        const { trouble: words, line, own } = said
        // the first one is most often the cause of the others
        setTrouble((t) => t ?? { words: words.slice(0, 400), line: typeof line === 'number' ? line : 0, own: own === true })
      }
      if (typeof said.blocked === 'string') setBlocked(true)
      if (said.point === null) point.current?.(null)
      const parts = asPointed(said.point)
      if (parts) point.current?.(parts)
    }
    window.addEventListener('message', hear)
    return () => {
      here.current = false
      window.removeEventListener('message', hear)
    }
  }, [id])

  const startOver = () => {
    forget(id)
    void read()
  }
  return { kept, keeps, trouble, blocked, startOver }
}
