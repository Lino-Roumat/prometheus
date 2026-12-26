// What the side panel shows, for each chat. Forgotten when Prometheus closes.

import { useMemo, useSyncExternalStore } from 'react'
import { send } from '../chat/send'
import { fileIn, opensFile, versionIn } from '../files/steps'
import { onPhone } from '../phone/on'
import { projectOf } from '../projects/state'
import { attempt, get, goTo, openChat, openProject, saveSetting, useApp } from '../store'
import { text } from '../text'
import type { Model, OpenChat } from '../types'
import { contentsOf, type Contents } from './contents'
import { findItems, refOf, type Found, type Place } from './items'

/** What the panel is open at. */
export type At =
  | { is: 'all' }
  /** Something a model wrote. `latest` moves along when a newer version is written. */
  | { is: 'piece'; ref: string; latest: boolean }
  /** A file in the project's folder, as one answer changed it, or as the last one did. */
  | { is: 'change'; path: string; messageId?: string }
  /** A file the person added to a question, or one of the project's own. */
  | { is: 'file'; id: string; own?: boolean }

interface Look {
  /** When it was opened here, counted up, or 0. In a split screen the last one opened is shown. */
  on: number
  at: At
  /** It has the whole window, and the chat waits behind it. */
  wide: boolean
  /** The page of creations it was opened from, so that is where "back" leads: all of them, or those of a project. */
  from: 'creations' | { project: string } | null
  /** The answer being written, or the last one that was. */
  watched: string | null
  /** What the panel opened by itself: pieces, and the steps that showed a file. */
  followed: string[]
  /** The answer during which the person chose for themselves, so the panel no longer moves by itself. */
  mine: string | null
  /** The person opened the chat at something, so an answer that is being written there is theirs too. */
  picked: boolean
  /** The answer that a change was asked of in the panel. */
  asked: string | null
}
const START: Look = { asked: null, on: 0, at: { is: 'all' }, wide: false, from: null, picked: false, watched: null, followed: [], mine: null }

export type Part = 'project' | 'chat'

let looks: Record<string, Look> = {}
let times = 0
/** Which of its two lists the panel shows for a chat in a project. */
let part: Part = 'project'
/** The panel fits beside the chat. Where it would cover the chat it only opens when it is asked for there. */
let room = true
const watchers = new Set<() => void>()
const watch = (w: () => void) => (watchers.add(w), () => void watchers.delete(w))
const tell = () => watchers.forEach((w) => w())
function change(chatId: string, to: Partial<Look>) {
  looks = { ...looks, [chatId]: { ...(looks[chatId] ?? START), ...to } }
  tell()
}
const look = (chatId: string) => looks[chatId] ?? START
/** Draws a part of the screen again when any of this changes. */
const useLooks = () => useSyncExternalStore(watch, () => looks)

/** Opens a chat at something that was made in it. */
export async function openCreation(chatId: string, ref: string, project?: string) {
  change(chatId, { on: ++times, at: { is: 'piece', ref, latest: true }, wide: true, from: project ? { project } : 'creations', picked: true })
  await openChat(chatId)
}

/** Shows a file of the project beside this chat. */
export const openFile = (chatId: string, id: string) => change(chatId, { on: ++times, at: { is: 'file', id, own: true }, from: null, mine: look(chatId).watched })

/** The chat whose things the panel shows, or null while it is closed: the one in use, unless something was only
 *  opened in another one beside it. */
function shownFor(): string | null {
  const s = get()
  const open = s.open?.chat.id
  if (!open || look(open).on) return open ?? null
  const other = s.split.map((o) => o.chat.id).filter((id) => look(id).on).sort((a, b) => look(b).on - look(a).on)[0]
  return other ?? (s.settings.aside && room && !onPhone ? open : null)
}

/** The same for the screen. */
export function useShownFor(): string | null {
  useLooks()
  useSyncExternalStore(watch, () => room)
  return useApp(shownFor)
}

/** Opens or closes the panel. Once closed it stays closed in every chat, and once open it stays open. */
export function toggle() {
  const open = get().open?.chat.id
  if (!open) return
  const stays = room && !onPhone
  if (shownFor()) {
    looks = Object.fromEntries(Object.entries(looks).map(([id, l]) => [id, { ...l, on: 0, wide: false, from: null, mine: l.watched }]))
    tell()
    if (stays) void saveSetting({ aside: false })
  } else {
    change(open, { on: stays ? 0 : ++times, mine: look(open).watched })
    if (stays) void saveSetting({ aside: true })
  }
}

/** Keeps an eye on how much room there is, for the part of the screen that holds the chat and the panel. */
export function watchRoom(box: HTMLElement): () => void {
  const measure = () => {
    // the same as in panel.css
    const now = box.clientWidth > 760
    if (now === room) return
    room = now
    tell()
  }
  measure()
  const seen = new ResizeObserver(measure)
  seen.observe(box)
  return () => seen.disconnect()
}

export function usePart(): [Part, (to: Part) => void] {
  return [useSyncExternalStore(watch, () => part), (to) => { part = to; tell() }]
}

// several parts of the screen ask for the same chat, so it is only worked out once
const known = new WeakMap<OpenChat['messages'], { running: string | null; versions: OpenChat['versions']; found: Found }>()
function foundIn({ messages, running, versions }: OpenChat): Found {
  const now = running?.messageId ?? null
  let last = known.get(messages)
  if (last?.running !== now || last.versions !== versions) known.set(messages, (last = { running: now, versions, found: findItems(messages, now, versions) }))
  return last.found
}
const NOTHING: Found = { items: [], answers: new Map(), places: new Map() }

export const useFound = (): Found => useApp((s) => (s.open ? foundIn(s.open) : NOTHING))

const EMPTY: Contents = { questions: [], files: [], changed: [] }
export function useContents(): Contents {
  const messages = useApp((s) => s.open?.messages)
  const running = useApp((s) => s.open?.running?.messageId ?? null)
  return useMemo(() => (messages ? contentsOf(messages, running) : EMPTY), [messages, running])
}

/** Null when the answer it came from is no longer on screen. */
function shown(found: Found, at: At): Place | null {
  const place = at.is === 'piece' && found.places.get(at.ref)
  if (!place) return null
  return at.latest ? { item: place.item, version: place.item.versions.length - 1 } : place
}

/** The panel, as the chat sees it that this part of the screen belongs to. */
export function usePanel() {
  const found = useFound()
  const chatId = useApp((s) => s.open?.chat.id) ?? ''
  const running = useApp((s) => s.open?.running?.messageId ?? null)
  const now = useLooks()[chatId] ?? START
  const on = useShownFor() === chatId
  const project = useApp((s) => (now.from && now.from !== 'creations' ? projectOf(s, now.from.project) : null))
  const place = useMemo(() => shown(found, now.at), [found, now.at])
  // a phone has a page for the project
  const ofProject = now.at.is === 'file' && !!now.at.own && !onPhone
  const show = (at: At) => change(chatId, { on: ++times, at, from: null, mine: now.watched })
  const go = (ref: string) => {
    const to = found.places.get(ref)
    if (to) show({ is: 'piece', ref, latest: to.version === to.item.versions.length - 1 })
  }
  return {
    found,
    place,
    on,
    at: now.at,
    show,
    go,
    toVersion: (n: number) => place?.item.versions[n] && go(place.item.versions[n].ref),
    wide: now.wide && now.at.is !== 'all',
    widen: () => change(chatId, { wide: !now.wide }),
    asked: now.asked,
    /** Asks for a change without leaving what is shown. False when it could not be sent. */
    ask: async (words: string, model: Model): Promise<boolean> => {
      const open = await attempt(send({ chatId, model, text: words }))
      if (open) change(chatId, { asked: open.messages.at(-1)!.id })
      return !!open
    },
    back: () => {
      if (project) return openProject(project.id)
      if (now.from) return goTo('creations')
      part = ofProject ? 'project' : 'chat'
      show({ is: 'all' })
    },
    backTo: project ? text.creations.backTo(project.name) : now.from ? text.creations.back : ofProject ? text.panel.backToProject : text.panel.back,
    /** Shows something as soon as the model starts writing it, unless the person chose otherwise.
     *  On a phone it would cover the answer, so there the person opens it. */
    follow: () => {
      const watched = running ?? now.watched
      if (now.picked) return change(chatId, { picked: false, watched, mine: watched })
      // a short piece can be finished before it was ever seen being written
      const made = found.items.flatMap((i) => i.versions).filter((v) => v.messageId === watched).sort((a, b) => a.at - b.at).map((v): [string, At] => [v.ref, { is: 'piece', ref: v.ref, latest: true }])
      const steps = get().open?.messages.find((m) => m.id === watched)?.steps ?? []
      const files = steps.filter(opensFile).map((s): [string, At] => [s.id, versionIn(s) ? { is: 'piece', ref: refOf(versionIn(s)!), latest: true } : { is: 'file', id: fileIn(s)!, own: true }])
      const fresh = [...made, ...files].filter(([ref]) => !now.followed.includes(ref))
      if (fresh.length && now.mine !== watched) change(chatId, { on: now.on || (onPhone ? 0 : ++times), at: fresh.at(-1)![1], watched, followed: [...now.followed, ...fresh.map(([ref]) => ref)] })
      else if (watched !== now.watched) change(chatId, { watched })
    },
  }
}
