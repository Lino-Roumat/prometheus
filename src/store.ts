// What the screen knows. The core owns the truth; this is the part being looked at.

import { createContext, useContext, useSyncExternalStore } from 'react'
import { putBack } from './chat/drafts'
import { asProblem, call, listen, shell } from './host'
import { keepOwn, withOwn } from './phone/own'
import { onPhone } from './phone/on'
import { makers, openers, phoneWatchers } from './ears'
import type { GitHubStatus } from './github/types'
import type { Apps, Chat, CoreEvent, Effort, Message, OpenChat, Preset, Problem, Progress, Project, Question, Settings, Source, Start, Step, Update } from './types'
import { addWords, putStep } from './words'

export type View = 'home' | 'chat' | 'settings' | 'projects' | 'project' | 'memory' | 'creations' | 'archive'

export interface State {
  ready: boolean
  /** Why the saved data could not be opened. */
  stuck: Problem | null
  view: View
  chats: Chat[]
  projects: Project[]
  /** The project whose page is open, or that the chat about to start goes to. */
  projectId: string | null
  /** The file that is open in the place of the project's page. */
  fileId: string | null
  busy: string[]
  /** The ones of these that wait for their turn. */
  waiting: string[]
  /** Steps that wait for the person, in any chat. */
  asking: Question[]
  opening: boolean
  /** The conversation the person is using. */
  open: OpenChat | null
  /** The conversations side by side, `open` among them. Empty without a split screen. It stays while the person
   *  looks at a page, and comes back with any of its conversations. */
  split: OpenChat[]
  /** null until the first look is done. */
  sources: Source[] | null
  settings: Settings
  favourites: string[]
  presets: Preset[]
  version: string
  apps: Apps
  /** Shown at the bottom until closed. */
  notice: Problem | null
  /** What was just put away, and the way back. */
  putAway: { name: string; back: () => void } | null
  /** Chosen for the chat that is about to start. */
  newModel: string | null
  newEffort: Effort | null
  newWeb: boolean | null
  /** Whether models can run programs. null until it is known. */
  programs: boolean | null
  /** null until it is known. */
  github: GitHubStatus | null
  /** Repositories on their way to this PC, by project. No percent while the person chooses where they go. */
  downloads: Record<string, { repo: string; percent: number | null }>
  /** The answer after which something was just remembered. */
  justSaved: string | null
  update: Update
  /** On a phone: the PC doesn't answer. */
  away: boolean
  /** On a phone: it was added just now. */
  welcome: boolean
}

let state: State = {
  ready: false, stuck: null, view: 'home', chats: [], projects: [], projectId: null, fileId: null, busy: [], waiting: [], asking: [], opening: false, open: null, split: [], sources: null, settings: withOwn({}), favourites: [],
  presets: [], version: '', apps: {}, notice: null, putAway: null, newModel: null, newEffort: null, newWeb: null, justSaved: null, programs: null, github: null, downloads: {}, update: { state: 'idle', went: null }, away: false, welcome: false,
}
const watchers = new Set<() => void>()

export function set(change: Partial<State>) {
  state = { ...state, ...change }
  watchers.forEach((w) => w())
}
export const get = () => state
/** Hears every change. */
export const watch = (w: () => void) => void watchers.add(w)

/** In a split screen, the conversation a part of the screen belongs to. For that part, it is the open one. */
export const Beside = createContext<string | null>(null)
const seenFrom = (id: string | null): State => (!id || state.open?.chat.id === id ? state : { ...state, open: state.split.find((o) => o.chat.id === id) ?? null })

/** Pick only what is needed: the part is drawn again when that value changes. */
export function useApp<T>(pick: (s: State) => T): T {
  const of = useContext(Beside)
  return useSyncExternalStore((w) => (watchers.add(w), () => watchers.delete(w)), () => pick(seenFrom(of)))
}

export const notify = (e: unknown) => set({ notice: asProblem(e) })

/** Does something, and says so if it fails. */
export async function attempt<T>(work: Promise<T>): Promise<T | null> {
  try {
    return await work
  } catch (e) {
    notify(e)
    return null
  }
}

// ---- start and events

export async function start() {
  try {
    await listen(onEvent)
  } catch (e) {
    return set({ stuck: asProblem(e) })
  }
  await load()
}

/** How often an answer ended or asked something, a chat changed, or something was said about a new version. */
let heard = 0

/** Reads everything. News that came meanwhile is newer than what was read: it stays, and everything is read once more. */
async function readAll(): Promise<{ read: Start; newer: boolean }> {
  const before = heard
  const read = await call<Start>('start')
  const newer = before !== heard
  // a list of chats that is still on its way was read before this one
  changes++
  const { busy, waiting, asking, chats, update } = state
  return { read: { ...read, ...(newer && state.ready && { busy, waiting, asking, chats, update }) }, newer }
}

async function load() {
  let newer = false
  try {
    const all = await readAll()
    newer = all.newer
    // what was typed before an update must be there when the message boxes are drawn
    const settings = withOwn(all.read.settings)
    if (!onPhone) settings.back = await call<Settings['back']>('recover_drafts')
    putBack(settings.back?.words ?? {})
    set({ ...all.read, settings, ready: true, stuck: null, away: false })
  } catch (e) {
    return set({ stuck: asProblem(e) })
  }
  if (newer) await renew()
  await lookForModels()
}

let renewing: Promise<void> | null = null
let again = false
/** Reads everything on the screen again: something was changed on another screen, or missed while the phone slept. */
async function renew(): Promise<void> {
  // several changes in a row are read once more at the end, not each time
  if (renewing) return void (again = true)
  renewing = (async () => {
    const all = await attempt(readAll())
    if (!all) return
    const s = all.read
    if (all.newer) again = true
    // the PC was updated meanwhile, and this screen belongs to the older version
    if (onPhone && s.version !== state.version) return set({ update: { state: 'leaving', version: s.version, went: null } }), location.reload()
    set({ ...s, settings: withOwn(s.settings), notice: state.notice ?? s.notice, away: false })
    leave((o) => !s.chats.some((c) => c.id === o.chat.id))
    const { projectId, view } = state
    if (projectId && !s.projects.some((p) => p.id === projectId)) goTo('projects')
    else if (view === 'chat' && !state.open) goTo('home')
    await Promise.all(onScreen().map((o) => reload(o.chat.id)))
  })()
  await renewing
  renewing = null
  if (again) {
    again = false
    await renew()
  }
}

/** News about an answer can overtake the reply that first shows it, so the latest is kept here. */
const latest = new Map<string, Progress | 'finished'>()

/** The chat as it was sent, with any news that got here first. */
function withNews(open: OpenChat): OpenChat {
  const news = open.running && latest.get(open.running.messageId)
  if (!news) return open
  if (news !== 'finished') return { ...open, running: news }
  void reload(open.chat.id)
  return open
}

/** Every conversation on the screen, or waiting for the person to come back to the split screen. */
export const onScreen = () => (state.split.length ? state.split : state.open ? [state.open] : [])
export const seen = (id: string) => onScreen().find((o) => o.chat.id === id) ?? null

/** Puts a conversation in the place of how it was before. */
function put(open: OpenChat) {
  const now = <T extends OpenChat | null>(o: T) => (o?.chat.id === open.chat.id ? open : o)
  set({ open: now(state.open), split: state.split.length ? state.split.map(now) : state.split })
}

/** Takes conversations off the screen. In a split screen the one beside goes on. */
export function leave(gone: (o: OpenChat) => boolean) {
  const all = onScreen()
  const left = all.filter((o) => !gone(o))
  if (left.length === all.length) return
  const at = all.findIndex((o) => o.chat.id === state.open?.chat.id)
  set({ open: state.open && gone(state.open) ? left[Math.min(at, left.length - 1)] ?? null : state.open, split: left.length > 1 ? left : [] })
}

function onEvent(e: CoreEvent) {
  if (e.type === 'chat') return putChat(e.chat)
  if (e.type === 'problem') return set({ notice: e.problem })
  if (e.type === 'models') return void lookForModels()
  // while the PC closes for a new version, it has nothing more to say
  if (e.type === 'elsewhere') return void (state.update.state !== 'leaving' && renew())
  if (e.type === 'app') return set({ apps: { ...state.apps, [e.step]: e } })
  if (e.type === 'update') return heard++, set({ update: e.update })
  if (e.type === 'creations') return makers.forEach((w) => w(e))
  if (e.type === 'versions') return e.chats.forEach((id) => void refreshOpen(id))
  if (e.type === 'tryout') return openers.forEach((w) => w(e))
  if (e.type === 'phones') return phoneWatchers.forEach((w) => w())
  if (e.type === 'away') return set({ away: true })
  if (e.type === 'removed') return set({ ready: false, stuck: { code: 'phone_unknown' } })
  if (e.type === 'back') {
    latest.clear()
    return void (state.ready ? renew().then(lookForModels) : load())
  }
  if (e.type === 'project') return set({ projects: state.projects.map((p) => (p.id === e.project.id ? e.project : p)) })
  if (e.type === 'download') {
    const known = state.downloads[e.projectId]
    return void (known && set({ downloads: { ...state.downloads, [e.projectId]: { ...known, percent: e.percent } } }))
  }
  const open = seen(e.chatId)
  if (e.type === 'begun') return void (open && reload(e.chatId))
  if (e.type === 'memory') {
    set({ justSaved: e.messageId })
    if (open) void reload(e.chatId)
    return
  }
  if (e.type === 'finished') {
    heard++
    latest.set(e.messageId, 'finished')
    set({ busy: state.busy.filter((id) => id !== e.chatId), waiting: state.waiting.filter((id) => id !== e.chatId), asking: state.asking.filter((q) => q.chat !== e.chatId) })
    void refreshChats()
    if (open) void reload(e.chatId)
    return
  }
  if (e.type === 'step') {
    heard++
    noteQuestion(e.chatId, e.step)
    if (open) change(open, e.messageId, open.running, (m) => putStep(m, e.step))
    return
  }
  const progress: Progress = e.type === 'phase' ? { messageId: e.messageId, phase: e.phase, behind: e.behind } : { messageId: e.messageId, phase: null, behind: null }
  latest.set(e.messageId, progress)
  if (!state.busy.includes(e.chatId)) set({ busy: [...state.busy, e.chatId] })
  const waits = e.type === 'phase' && e.phase === 'waiting'
  if (waits !== state.waiting.includes(e.chatId)) set({ waiting: waits ? [...state.waiting, e.chatId] : state.waiting.filter((id) => id !== e.chatId) })
  if (!open) return
  if (e.type === 'phase') return put({ ...open, running: progress })
  change(open, e.messageId, progress, (m) => addWords(m, e))
}

function noteQuestion(chat: string, step: Step) {
  const known = state.asking.some((q) => q.step === step.id)
  if (known === (step.state === 'asking')) return
  if (known) return set({ asking: state.asking.filter((q) => q.step !== step.id) })
  set({ asking: [...state.asking, { step: step.id, chat }] })
  if (!document.hasFocus()) void shell('call_back')
}

/** Changes one answer. When something before the change was missed, the chat is read again. */
function change(open: OpenChat, messageId: string, running: Progress | null, how: (m: Message) => Message | null) {
  const messages = open.messages.map((m) => (m.id === messageId ? how(m) : m))
  if (messages.includes(null)) return void reload(open.chat.id)
  put({ ...open, messages: messages as Message[], running })
}

// ---- chats

let changes = 0
export function putChat(chat: Chat) {
  changes++
  heard++
  const chats = [chat, ...state.chats.filter((c) => c.id !== chat.id)].sort((a, b) => b.updatedAt - a.updatedAt)
  set({ chats })
  const open = seen(chat.id)
  if (open) put({ ...open, chat })
}

let listing = 0
export async function refreshChats(): Promise<void> {
  const request = ++listing
  const before = ++changes
  const chats = await attempt(call<Chat[]>('chats'))
  // A newer list request takes over. Retrying both would keep invalidating each other.
  if (request !== listing) return
  // a chat that changed meanwhile, such as one that just got its name, must not be put back
  if (chats && before === changes) set({ chats })
  else if (chats) await refreshChats()
}

// A background refresh of the old chat must never cancel a choice made in the sidebar.
let navigation = 0

/** The newest reading of each chat. The older ones are worth nothing. */
const readings = new Map<string, number>()
function reading(id: string): () => boolean {
  const mine = (readings.get(id) ?? 0) + 1
  readings.set(id, mine)
  return () => readings.get(id) === mine
}

/** Takes in a chat as it was sent. The person stays where they are. */
export function take(open: OpenChat, change: Partial<State> = {}) {
  const id = open.chat.id
  // whatever was read of it before this
  reading(id)
  const busy = state.busy.filter((b) => b !== id)
  const running = open.running && latest.get(open.running.messageId) !== 'finished'
  const chats = state.chats.some((c) => c.id === id) ? state.chats : [open.chat, ...state.chats]
  set({ ...change, chats, busy: running ? [...busy, id] : busy })
  put(open)
  put(withNews(open))
}

/** Leads to a chat. In a split screen it takes the place of the one in use, unless it is there already. */
export function show(open: OpenChat) {
  navigation++
  const { split, view } = state
  const at = split.some((o) => o.chat.id === open.chat.id) ? open.chat.id : view === 'chat' ? state.open?.chat.id : null
  const next = split.map((o) => (o.chat.id === at ? open : o))
  take(open, { opening: false, open, split: next.includes(open) ? next : [], view: 'chat', projectId: null, fileId: null })
}

/** Shows what the person did in a chat, without taking them away from another one beside it. */
export const answered = (open: OpenChat) => (state.view === 'chat' && seen(open.chat.id) ? take(open) : show(open))

/** Reads a chat, unless the person moved on or a newer reading began. */
async function read(id: string, current: () => boolean): Promise<OpenChat | null> {
  const before = changes
  const open = await attempt(call<OpenChat>('chat', { id }))
  if (!current()) return null
  // its name or model may have changed while the reply was on its way
  return open && before !== changes ? read(id, current) : open
}

/** Reads a chat on the screen again, after a change made outside the usual events. */
export async function refreshOpen(id: string) {
  if (seen(id)) await reload(id)
}

async function reload(id: string) {
  const newest = reading(id)
  const open = await read(id, () => !!seen(id) && newest())
  if (open && seen(id)) put(withNews(open))
}

/** Reads a chat the person chose, and does something with it unless they chose something else meanwhile. */
export async function reach(id: string, then: (open: OpenChat) => void) {
  const turn = ++navigation
  set({ opening: true })
  const open = await read(id, () => turn === navigation)
  if (turn !== navigation) return
  if (open) then(open)
  else set({ opening: false })
}

export async function openChat(id: string) {
  const beside = state.view === 'chat' && state.split.find((o) => o.chat.id === id)
  if (beside) return set({ open: beside })
  await reach(id, show)
}

// ---- pages

export function goTo(view: Exclude<View, 'chat' | 'project'>) {
  navigation++
  set({ view, opening: false, open: null, projectId: null, fileId: null, newModel: null, newEffort: null, newWeb: null })
  if (view === 'settings') void lookForModels()
}

export function openProject(id: string, file: string | null = null) {
  goTo('projects')
  set({ view: 'project', projectId: id, fileId: file })
}

// ---- models

let looking: Promise<void> | null = null
export function lookForModels(): Promise<void> {
  if (!state.ready) return Promise.resolve()
  looking ??= attempt(call<Source[]>('sources')).then((sources) => {
    looking = null
    if (sources) set({ sources })
    else if (!state.sources) set({ sources: [] })
  })
  return looking
}

export async function saveSetting(change: Settings) {
  set({ settings: { ...state.settings, ...change } })
  for (const [key, value] of Object.entries(keepOwn(change))) await attempt(call('set', { key, value }))
}
