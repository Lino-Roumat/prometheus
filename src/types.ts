// The shapes the core sends. They mirror the Rust ones in core/src.

export type Place = 'local' | 'cloud'
export type Effort = 'off' | 'on' | 'low' | 'medium' | 'high' | 'max'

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
  projectId: string | null
  /** The model may search the web. */
  web: boolean
  /** The main chat of its project. */
  main: boolean
  /** The chat it was branched off from, while that exists. */
  branchOf: string | null
  /** The chat that first gave it a job, while that exists. */
  parent: string | null
  /** It gave out jobs itself and has not heard of all of them, so its last answer is not its last word. */
  waits: boolean
  /** How its last answer ended, or that it is being written. */
  last: Message['state'] | null
  /** The person put it away. */
  archived: boolean
}

/** A thread that comes back with a question to the chat that gave it a job. No answer when it did not finish. */
export interface Brought {
  thread: string
  name: string
  answer: string | null
}

/** What the model could not read of the files. */
export interface FilesLeft {
  /** Files of the project of which it only read parts. */
  partial: number
  /** The same for files added to the questions. Answers from before 1.5.3 don't say. */
  attached?: number
  pictures: number
}

export interface FileInfo {
  id: string
  name: string
  kind: 'image' | 'text'
  size: number
  /** For a zip: how many of its files can be read, and how many there are. */
  inside?: [number, number]
  /** How many older versions there are, from before a model changed it. */
  versions?: number
  /** When its words were last changed. Other than before means that there is something new to read. */
  changedAt?: number
}

/** What was found in a zip. Of the last two only the names are kept. */
export interface ZipFiles {
  files: { name: string; text: string }[]
  left: string[]
  secret: string[]
}

export interface Project {
  id: string
  name: string
  about: string
  instructions: string
  icon: string
  colour: string
  pinned: boolean
  /** The person put it away, with everything in it. */
  archived: boolean
  createdAt: number
  updatedAt: number
  files: FileInfo[]
  /** Where the coding agent works, on this PC. */
  folder: string | null
  /** What that folder is a copy of, on GitHub. */
  repo: Repo | null
}

export interface Repo {
  /** Its owner and its name, such as "lino/boat". */
  name: string
  main: string
  private: boolean
  archived: boolean
  /** The pull request the folder was last on. */
  pull: { number: number; title: string; branch: string } | null
}

/** One the person let Prometheus use. */
export interface RepoOffer {
  name: string
  about: string
  private: boolean
}

/** How a project's folder stands. Without a repository only `found`: the one it seems to be a copy of. */
export interface RepoState {
  branch?: string | null
  changed?: number
  unsent?: number
  found?: string | null
}

/** What would go to GitHub with a new repository. */
export interface NewRepoLook {
  /** The project's folder becomes its copy. */
  joins: boolean
  files: object[]
  kept: string[]
  mark: string | null
}

export interface GitHubStatus {
  /** Null when not connected. */
  login: string | null
  web: string
  /** The page where the person chooses repositories. */
  choose: string
}

export interface Memory {
  id: string
  kind: 'you' | 'answers' | 'project'
  projectId: string | null
  text: string
  /** The chat it was learned in, while that chat exists. */
  chatId: string | null
  byPerson: boolean
  learnedAt: number
}

/** What was remembered after an answer. */
export interface MemoryStep {
  act: 'saved' | 'forgot'
  canUndo: boolean
  undone: boolean
  facts: string[]
}

/** One use of a tool. */
export interface Step {
  id: string
  /** Steps with the same number were asked for at the same time. */
  round: number
  tool: string
  state: 'waiting' | 'running' | 'asking' | 'done' | 'failed' | 'refused' | 'stopped'
  /** Each tool has its own form, see src/steps/kinds.tsx. */
  shown: unknown
  /** How much of the answer and of the thinking was there before it. */
  bodyAt: number
  thinkingAt: number
  totalMs: number | null
}

/** What an answer changed in the project's folder. */
export interface Changes {
  state: 'running' | 'done' | 'undoing' | 'undone' | 'bringingBack'
  /** Prometheus closed before the answer ended. */
  cutShort: boolean
  changes: { kind: 'new' | 'changed' | 'deleted'; path: string }[]
  /** What undo does not cover, and why. */
  leftOut: Record<string, 'rebuilt' | 'unreadable'>
}

/** A step that waits for the person, and its chat. */
export interface Question {
  step: string
  chat: string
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
  /** What it took. null when it is not known, such as for an answer that was stopped. */
  usage: Usage | null
  leftOut: number
  filesLeft: FilesLeft | null
  /** How many remembered facts did not fit. */
  factsLeft: number
  memory: MemoryStep | null
  steps: Step[]
  changes: Changes | null
  createdAt: number
  files: FileInfo[]
  versions: string[]
  /** It came along when this chat was branched off. */
  copied: boolean
  /** Who wrote a question when it was not the person: the main chat gave a job, Prometheus brings results, or a model
   *  began this chat because the person asked for it in another one. */
  writtenBy: 'job' | 'results' | 'asked' | 'answers' | null
  /** The threads whose results come with this question. */
  brings: Brought[]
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
  tools: boolean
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
  aliases?: Record<string, string>
  expandWork?: boolean
  theme?: 'light' | 'dark' | 'windows'
  size?: 'small' | 'medium' | 'large'
  animate?: boolean
  model?: string
  effort?: Effort
  /** Remember things. On unless turned off. */
  memory?: boolean
  /** Cloud models may read it. Off unless turned on. */
  memoryCloud?: boolean
  /** Web search in new chats. On unless turned off. */
  web?: boolean
  /** New versions come by themselves. They do unless turned off. */
  updates?: boolean
  /** The newest version whose tour was shown. */
  toured?: string
  /** Where the person was when Prometheus closed for an update, and the version before it. */
  back?: { request?: string; attachments?: boolean; from?: string; chat: string | null; beside?: string[]; words: Record<string, string> } | null
  /** The sidebar on the right is open. */
  aside?: boolean
}

/** What is known about a newer Prometheus, and how the last update went. See core/src/update/mod.rs. */
export type Update = { went: { version: string; well: boolean } | null } & (
  | { state: 'idle' | 'looking' | 'current' }
  | { state: 'fetching'; version: string; percent: number }
  | { state: 'ready' | 'leaving'; version: string; request?: string }
  | { state: 'trouble'; problem: Problem }
)

/** A page an answer may lean on. The model writes its number, like [2]. */
export interface WebSource {
  n: number
  title: string
  url: string
  date?: string
}

/** A search, or a page that was read. */
export interface Looked {
  what: string
  sources: WebSource[]
  problem?: Problem
}

/** The free search service, and what is left of its allowance. */
export interface WebStatus {
  service: string
  searches: number
  daily: number
  againAt: number
}

/** An answer whose pages should be opened, to see whether they work. */
export type TryOut = { ask: string; chatId: string; messageId: string; body: string }

/** What became of the apps the person opened with Play, by the step that offered them. The trouble is what one
 *  wrote last when it ended and was not meant to. */
export type Apps = Record<string, { now: 'starting' | 'open' | 'closed'; trouble: string | null }>

export interface Start {
  chats: Chat[]
  projects: Project[]
  busy: string[]
  waiting: string[]
  asking: Question[]
  settings: Settings
  favourites: string[]
  presets: Preset[]
  notice: Problem | null
  version: string
  apps: Apps
  update: Update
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

export interface Usage {
  input: number
  output: number
  context: number
  limit: number | null
  /** Tokens written each second. */
  speed: number | null
  /** The model app did not say how much it read, so Prometheus estimated it. The same for what it wrote. */
  inputGuessed: boolean
  outputGuessed: boolean
}

export type CoreEvent =
  | Words
  | ({ type: 'phase'; chatId: string } & Progress)
  | { type: 'step'; chatId: string; messageId: string; step: Step }
  | { type: 'begun'; chatId: string }
  | { type: 'finished'; chatId: string; messageId: string }
  | { type: 'chat'; chat: Chat }
  | { type: 'models' }
  | { type: 'memory'; chatId: string; messageId: string }
  | { type: 'project'; project: Project }
  | { type: 'download'; projectId: string; percent: number }
  | { type: 'app'; step: string; now: Apps[string]['now']; trouble: string | null }
  | { type: 'elsewhere' }
  | { type: 'creations'; ask: string }
  | ({ type: 'tryout' } & TryOut)
  | { type: 'phones' }
  | { type: 'update'; update: Update }
  | { type: 'problem'; problem: Problem }
  // these three are said on the phone itself, by src/phone/door.ts
  | { type: 'away' }
  | { type: 'back' }
  | { type: 'removed' }
