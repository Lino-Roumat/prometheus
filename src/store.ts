// What the screen knows. The core owns the truth; this is the part being looked at.

import { useSyncExternalStore } from 'react'
import { putBack } from './chat/drafts'
import { asProblem, call, listen, shell } from './host'
import { keepLook, withOwnLook } from './phone/look'
import { onPhone } from './phone/on'
import type { Chat, CoreEvent, Effort, GitHubStatus, Message, Model, OpenChat, Preset, Problem, Progress, Project, Question, Settings, Source, Start, Step, Update } from './types'
import { addWords, putStep } from './words'

export type View = 'home' | 'chat' | 'settings' | 'projects' | 'project' | 'memory' | 'creations'

export interface State {
  ready: boolean
  /** Why the saved data could not be opened. */
  stuck: Problem | null
  view: View
  chats: Chat[]
  projects: Project[]
  /** The project whose page is open, or that the chat about to start goes to. */
  projectId: string | null
  busy: string[]
  /** The ones of these that wait for their turn. */
  waiting: string[]
  /** Steps that wait for the person, in any chat. */
  asking: Question[]
  opening: boolean
  open: OpenChat | null
  /** null until the first look is done. */
  sources: Source[] | null
  settings: Settings
  favourites: string[]
  presets: Preset[]
  version: string
  /** Shown at the bottom until closed. */
  notice: Problem | null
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
  /** null on a phone, and until it is known. */
  update: Update | null
  /** Prometheus is about to close for a new version. */
  restarting: boolean
  /** On a phone: the PC doesn't answer. */
  away: boolean
  /** On a phone: it was added just now. */
  welcome: boolean
}

let state: State = {
  ready: false, stuck: null, view: 'home', chats: [], projects: [], projectId: null, busy: [], waiting: [], asking: [], opening: false, open: null, sources: null, settings: withOwnLook({}), favourites: [],
  presets: [], version: '', notice: null, newModel: null, newEffort: null, newWeb: null, justSaved: null, programs: null, github: null, downloads: {}, update: null, restarting: false, away: false, welcome: false,
}
const watchers = new Set<() => void>()

export function set(change: Partial<State>) {
  state = { ...state, ...change }
  watchers.forEach((w) => w())
}
export const get = () => state
/** Hears every change. */
export const watch = (w: () => void) => void watchers.add(w)

/** Pick only what is needed: the part is drawn again when that value changes. */
export function useApp<T>(pick: (s: State) => T): T {
  return useSyncExternalStore((w) => (watchers.add(w), () => watchers.delete(w)), () => pick(state))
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

/** How often an answer ended or asked something, or a chat changed. */
let heard = 0

/** Reads everything. News that came meanwhile is newer than what was read: it stays, and everything is read once more. */
async function readAll(): Promise<{ read: Start; newer: boolean }> {
  const before = heard
  const read = await call<Start>('start')
  const newer = before !== heard
  // a list of chats that is still on its way was read before this one
  changes++
  const { busy, waiting, asking, chats } = state
  return { read: { ...read, ...(newer && state.ready && { busy, waiting, asking, chats }) }, newer }
}

async function load() {
  let newer = false
  try {
    const all = await readAll()
    newer = all.newer
    // what was typed before an update must be there when the message boxes are drawn
    if (!onPhone) putBack(all.read.settings.back?.words ?? {})
    set({ ...all.read, settings: withOwnLook(all.read.settings), ready: true, stuck: null, away: false })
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
    if (onPhone && s.version !== state.version) return location.reload()
    set({ ...s, settings: withOwnLook(s.settings), notice: state.notice ?? s.notice, away: false })
    const { open, projectId, view } = state
    if (projectId && !s.projects.some((p) => p.id === projectId)) goTo('projects')
    // its main chat was begun, or put away, on another screen
    else if (view === 'project' && projectId && mainOf(state, projectId)?.id !== open?.chat.id) openProject(projectId)
    else if (open && !s.chats.some((c) => c.id === open.chat.id)) goTo('home')
    else if (open) await reload(open.chat.id)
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

/** Parts of the screen that show which phones may come in. */
export const phoneWatchers = new Set<() => void>()

function onEvent(e: CoreEvent) {
  if (e.type === 'chat') return putChat(e.chat)
  if (e.type === 'problem') return set({ notice: e.problem })
  if (e.type === 'models') return void lookForModels()
  if (e.type === 'elsewhere') return void renew()
  if (e.type === 'update') return set({ update: e.update })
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
    if (known) set({ downloads: { ...state.downloads, [e.projectId]: { ...known, percent: e.percent } } })
    return
  }
  const open = state.open?.chat.id === e.chatId ? state.open : null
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
  if (e.type === 'phase') return set({ open: { ...open, running: progress } })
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
  set({ open: { ...open, messages: messages as Message[], running } })
}

// ---- chats

let changes = 0
export function putChat(chat: Chat) {
  changes++
  heard++
  const chats = [chat, ...state.chats.filter((c) => c.id !== chat.id)].sort((a, b) => b.updatedAt - a.updatedAt)
  set({ chats, open: state.open?.chat.id === chat.id ? { ...state.open, chat } : state.open })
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
let refreshing = 0
export function show(open: OpenChat) {
  navigation++
  const id = open.chat.id
  const busy = state.busy.filter((b) => b !== id)
  const running = open.running && latest.get(open.running.messageId) !== 'finished'
  // the main chat of a project is on the page of that project
  const { main, projectId } = open.chat
  const chats = state.chats.some((c) => c.id === id) ? state.chats : [open.chat, ...state.chats]
  set({ opening: false, open, chats, view: main ? 'project' : 'chat', projectId: main ? projectId : null, busy: running ? [...busy, id] : busy })
  set({ open: withNews(open) })
}

/** Reads a chat, unless the person moved on or a newer reading began. */
async function read(id: string, current: () => boolean): Promise<OpenChat | null> {
  const before = changes
  const open = await attempt(call<OpenChat>('chat', { id }))
  if (!current()) return null
  // its name or model may have changed while the reply was on its way
  return open && before !== changes ? read(id, current) : open
}

/** Reads the open chat again, after a change made outside the usual events. */
export async function refreshOpen(id: string) {
  if (state.open?.chat.id === id) await reload(id)
}

async function reload(id: string) {
  const turn = navigation
  const request = ++refreshing
  const open = await read(id, () => turn === navigation && request === refreshing)
  if (open && state.open?.chat.id === id) set({ open: withNews(open) })
}

export async function openChat(id: string) {
  const turn = ++navigation
  set({ opening: true })
  const open = await read(id, () => turn === navigation)
  if (turn !== navigation) return
  if (open) show(open)
  else set({ opening: false })
}

export function goTo(view: Exclude<View, 'chat' | 'project'>) {
  navigation++
  set({ view, opening: false, open: null, projectId: null, newModel: null, newEffort: null, newWeb: null })
  if (view === 'settings') void lookForModels()
}

export function openProject(id: string) {
  goTo('projects')
  set({ view: 'project', projectId: id })
  const main = mainOf(state, id)
  if (main) void openChat(main.id)
}

export const mainOf = (s: State, projectId: string | null): Chat | undefined => s.chats.find((c) => c.main && c.projectId === projectId)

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

export const allModels = (s: State): Model[] => s.sources?.flatMap((x) => x.models) ?? []

/** The model for the open chat, or for the one about to start. */
export function chosenModel(s: State): Model | null {
  const all = allModels(s)
  const find = (key?: string | null) => all.find((m) => m.key === key)
  if (s.open) return find(s.open.chat.model) ?? null
  // a project goes on with the model last used in it, so its files don't go anywhere new by surprise
  const last = s.projectId ? s.chats.find((c) => c.projectId === s.projectId && find(c.model)) : null
  return find(s.newModel) ?? find(last?.model) ?? usualModel(s)
}

/** The model for new chats: the one chosen in Settings, or the one most likely to answer at once. */
export function usualModel(s: State): Model | null {
  const all = allModels(s)
  return all.find((m) => m.key === s.settings.model) ?? all.find((m) => m.loaded) ?? all[0] ?? null
}

export const chosenEffort = (s: State): Effort => s.open?.chat.effort ?? s.newEffort ?? s.settings.effort ?? 'medium'

/** Whether the model may search the web in the open chat, or in the one about to start. */
export const webOn = (s: State): boolean => s.open?.chat.web ?? s.newWeb ?? s.settings.web ?? true

/** The closest effort a model offers, the same way the core decides it. */
export function nearestEffort(m: Model, wanted: Effort): Effort | null {
  const e = m.efforts
  if (!e.length) return null
  if (e.includes(wanted)) return wanted
  if (wanted === 'off') return e[0]!
  return e.includes('on') ? 'on' : e.includes('medium') ? 'medium' : e[e.length - 1]!
}

export async function choose(change: { model?: string; effort?: Effort; web?: boolean }) {
  if (state.open) {
    const chat = await attempt(call<Chat>('change_chat', { id: state.open.chat.id, ...change }))
    if (chat) putChat(chat)
    return
  }
  if (change.model) set({ newModel: change.model })
  if (change.effort) set({ newEffort: change.effort })
  if (change.web !== undefined) set({ newWeb: change.web })
  // the first choice ever becomes the usual one
  if (change.model && !state.settings.model) await saveSetting({ model: change.model })
}

export async function saveSetting(change: Settings) {
  set({ settings: { ...state.settings, ...change } })
  for (const [key, value] of Object.entries(keepLook(change))) await attempt(call('set', { key, value }))
}

export async function favourite(id: string, on: boolean) {
  set({ favourites: on ? [...state.favourites, id] : state.favourites.filter((f) => f !== id) })
  await attempt(call('favourite', { id, on }))
}
