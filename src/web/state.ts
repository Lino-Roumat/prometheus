import { useRef } from 'react'
import { told } from '../steps/say'
import { useApp } from '../store'
import type { Message } from '../types'
import { lookedUp, named, pages, type Named } from './sources'

/** The sources of an answer. The numbers a model writes count for the whole chat, so earlier answers matter. */
export function useSources(m: Message): Named[] {
  const messages = useApp((s) => s.open?.messages)
  const last = useRef<Named[]>([])
  const upTo = messages?.slice(0, messages.findIndex((x) => x.id === m.id) + 1) ?? []
  const own = lookedUp(m)
  const now = named(told(m).answer, pages(upTo.flatMap(lookedUp)), pages(own))
  // the same list stays the same object, so the answer is not drawn again with every new word elsewhere
  if (JSON.stringify(now) !== JSON.stringify(last.current)) last.current = now
  return last.current
}
