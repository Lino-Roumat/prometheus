// The shapes the core sends. They mirror the Rust ones in core/src.

export type Place = 'local' | 'cloud'
export type Effort = 'off' | 'on' | 'low' | 'medium' | 'high'

export interface Problem {
  code: string
  app?: string
  detail?: string
}

export interface Chat {
  id: string
  title: string
  named: boolean
  pinned: boolean
  model: string | null
  effort: Effort
  createdAt: number
  updatedAt: number
}

export interface FileInfo {
  id: string
  name: string
  kind: 'image' | 'text'
  size: number
}

export interface Message {
  id: string
  chatId: string
  parentId: string | null
  role: 'user' | 'assistant'
  body: string
  thinking: string
  state: 'done' | 'waiting' | 'running' | 'stopped' | 'interrupted' | 'failed'
  problem: Problem | null
  model: string | null
  modelName: string | null
  place: Place | null
  thinkingMs: number | null
  totalMs: number | null
  leftOut: number
  createdAt: number
  files: FileInfo[]
  versions: string[]
}

export type Phase = 'waiting' | 'opening' | 'loading' | 'reading'

export interface Progress {
  messageId: string
  phase: Phase | null
  /** The chat being answered first, while waiting. */
  behind: string | null
}

export interface OpenChat {
  chat: Chat
  messages: Message[]
  running: Progress | null
}

export interface Model {
  key: string
  id: string
  name: string
  source: string
  sourceName: string
  place: Place
  vision: boolean
  efforts: Effort[]
  memory: number | null
  loaded: boolean
  free: boolean
}

export interface Source {
  id: string
  kind: string
  name: string
  place: Place
  status: 'ready' | 'closed' | 'locked' | 'trouble'
  problem: Problem | null
  models: Model[]
  added: boolean
}

export interface Preset {
  kind: string
  name: string
  url: string
  keys: string
}

export interface Found {
  chatId: string
  title: string
  excerpt: string
  updatedAt: number
}

export interface Settings {
  theme?: 'light' | 'dark' | 'windows'
  size?: 'small' | 'medium' | 'large'
  animate?: boolean
  model?: string
  effort?: Effort
}

export interface Start {
  chats: Chat[]
  busy: string[]
  settings: Settings
  favourites: string[]
  presets: Preset[]
  notice: Problem | null
  version: string
}

export interface Words {
  type: 'words'
  chatId: string
  messageId: string
  bodyAt: number
  body: string
  thinkingAt: number
  thinking: string
  thinkingMs: number | null
}

export type CoreEvent =
  | Words
  | ({ type: 'phase'; chatId: string } & Progress)
  | { type: 'finished'; chatId: string; messageId: string }
  | { type: 'chat'; chat: Chat }
  | { type: 'problem'; problem: Problem }
