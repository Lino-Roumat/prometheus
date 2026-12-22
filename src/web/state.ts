import { told } from '../steps/say'
import { useApp, type State } from '../store'
import type { Message, WebSource } from '../types'
import { lookedUp, named, pages } from './sources'

const NONE: WebSource[] = []
const found = new WeakMap<Message[], WebSource[]>()
const listed = new Map<string, WebSource[]>()

/** Every page found in the open chat. A page keeps its number in the whole chat. */
function known(s: State): WebSource[] {
  const messages = s.open?.messages
  if (!messages) return NONE
  let all = found.get(messages)
  if (!all) found.set(messages, (all = keep(s.open!.chat.id, pages(messages.flatMap(lookedUp)))))
  return all
}

/** The same list stays the same object, so an answer is not drawn again for every new word. */
function keep(of: string, list: WebSource[]): WebSource[] {
  const before = listed.get(of) ?? NONE
  if (before.length === list.length && before.every((s, n) => s.n === list[n]!.n)) return before
  listed.set(of, list)
  return list
}

export const useKnownSources = () => useApp(known)

/** The sources of an answer. It can name pages that were found for an earlier one. */
export function useSources(m: Message): WebSource[] {
  const all = useKnownSources()
  return all.length ? keep(m.id, named(told(m).answer, all, pages(lookedUp(m)))) : NONE
}
