// The words for what a model does in Prometheus itself: see src/inside.

import { when } from './projects'

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`

type What = 'conversation' | 'project' | 'creation' | 'file' | 'memory' | 'setting' | 'model' | 'connector'
/** What there is one of, and several. */
const NAMES: Record<What, [string, string]> = {
  conversation: ['chat', 'chats'], project: ['project', 'projects'], creation: ['creation', 'creations'], file: ['file', 'files'],
  memory: ['thing it remembers', 'things it remembers'], setting: ['setting', 'settings'], model: ['model', 'models'], connector: ['connector', 'connectors'],
}
const names = (what: string, n: number) => NAMES[what as What]?.[n === 1 ? 0 : 1] ?? ''

const settings: Record<string, string> = {
  theme: 'Theme', text_size: 'Text size', animation: 'Animate Nano', show_work: 'Show work while answering', effort_for_new_conversations: 'Effort for new chats',
  web_search_in_new_conversations: 'Web search in new chats', memory: 'Memory', memory_for_cloud_models: 'Memory for cloud models', automatic_updates: 'Automatic updates', model_for_new_conversations: 'Model for new chats',
}
const values: Record<string, string> = { on: 'On', off: 'Off', light: 'Light', dark: 'Dark', windows: 'Same as Windows', small: 'Small', medium: 'Medium', large: 'Large', low: 'Low', high: 'High' }

export const inside = {
  label: 'What was done in Prometheus',
  open: 'Open',
  openSettings: 'Open settings',
  undo: 'Undo',
  undone: 'Taken back',
  yours: 'Only you can do this',
  /** Over the first message of a chat that a model began. */
  asked: 'Written by Prometheus, because you asked for this chat',

  /** Beside Nano and in the list of steps, while it works. */
  now: {
    look: (what: string) => ({ conversations: 'Looking at your chats', projects: 'Looking at your projects', creations: 'Looking at your creations', memory: 'Looking at what it remembers', settings: 'Looking at your settings', models: 'Looking at your models', connectors: 'Looking at your connectors' })[what] ?? 'Looking around in Prometheus',
    add: 'Adding it',
    change: 'Changing it',
    remove: 'Tidying up',
    update: 'Looking for a new version',
  },
  looked: (what: string) => ({ conversations: 'Looked at your chats', projects: 'Looked at your projects', creations: 'Looked at your creations', memory: 'Looked at what it remembers', settings: 'Looked at your settings', models: 'Looked at your models', connectors: 'Looked at your connectors' })[what] ?? 'Looked around in Prometheus',
  notDone: 'Could not do it',
  refused: 'You said no, so nothing was changed',
  same: 'It was like that already',
  newest: 'It is the newest version already',
  version: (v: string) => `Got version ${v}`,

  /** What was done, in a few words. The name stands under it. */
  added: { conversation: 'Started a chat', project: 'Made a project', file: 'Added a file to the project', memory: 'Remembered' } as Record<string, string>,
  addedTo: (place: string) => `Added a file to ${place}`,
  changed: (what: string, field: string, to: string) =>
    ({
      name: `Renamed the ${names(what, 1)}`, pinned: to === 'true' || to === 'on' ? 'Pinned' : 'Unpinned', project: to === 'none' ? 'Taken out of its project' : `Moved to ${to}`, model: `Now uses ${to}`, effort: `Reasoning effort: ${values[to] ?? to}`,
      web_search: to === 'true' || to === 'on' ? 'Web search on' : 'Web search off', about: 'Changed what the project is about', instructions: 'Changed the instructions', add_to_instructions: 'Added to the instructions', icon: 'Changed the icon', colour: 'Changed the colour',
      main_conversation: 'Began a new main chat', text: 'Changed what it remembers', favourite: to === 'true' || to === 'on' ? 'Added to your favourites' : 'Taken out of your favourites', in_list: to === 'true' || to === 'on' ? 'Added to your models' : 'Taken out of your models',
      running: to === 'true' || to === 'on' ? 'Started' : 'Stopped',
    })[field] ?? `Changed the ${names(what, 1)}`,
  setting: (name: string) => settings[name] ?? name,
  value: (to: string) => values[to] ?? to,
  removed: (what: string, how: string, n: number) => {
    const all = n === 1 ? `the ${names(what, 1)}` : count(n, ...(NAMES[what as What] ?? ['', '']))
    if (what === 'memory') return n === 1 ? 'Forgot this' : `Forgot ${n} things`
    if (what === 'connector') return 'Disconnected'
    return `${how === 'archive' ? 'Archived' : how === 'bring_back' ? 'Brought back' : 'Deleted'} ${all}`
  },

  ask: {
    title: (what: string, how: string, n: number) => {
      const all = n === 1 ? `this ${names(what, 1)}` : `these ${n} ${names(what, n)}`
      if (what === 'memory') return n === 1 ? 'Forget this?' : `Forget these ${n} things?`
      if (what === 'connector') return n === 1 ? 'Disconnect this?' : 'Disconnect these?'
      return `${how === 'archive' ? 'Archive' : 'Delete'} ${all}?`
    },
    why: (what: string, how: string, n: number) => {
      const [it, is] = n === 1 ? ['it', 'It stays'] : ['them', 'They stay']
      return how === 'archive'
        ? `Out of your lists, but not lost. You find ${it} in the archive, and can bring ${it} back at any time.`
        : ({
            conversation: `Gone for good, with everything made in ${it}. ${is} in any daily or pre-update backups made while it existed.`,
            project: `Gone for good, with all chats in ${it}, everything made in them, the files, the instructions and what was remembered about ${it}. A folder on your PC and a repository on GitHub stay as they are.`,
            creation: `Out of every list for good. The answer that made ${it} stays in its chat.`,
            file: `The project will no longer have ${it}. The original on your PC is not touched.`,
            memory: 'Prometheus will no longer know this. You can still take it back below the answer.',
            connector: 'The sign-in or key is removed from this PC. Your chats stay.',
          })[what] ?? ''
    },
    here: (what: string) => (what === 'project' ? 'The chat you are in now belongs to it, and closes when it is deleted.' : 'You are in one of these chats now. It closes when it is deleted.'),
    take: (name: string) => `Include ${name}`,
    about: (a: { at?: number; chats?: number; files?: number; kind?: string; project?: string } | null): string =>
      a ? [a.kind, a.project, a.chats !== undefined && count(a.chats, 'chat'), a.files ? count(a.files, 'file') : '', a.at && when(a.at)].filter(Boolean).join(', ') : '',
    yes: (what: string, how: string, n: number, of: number) => {
      const word = what === 'memory' ? 'Forget' : what === 'connector' ? 'Disconnect' : how === 'archive' ? 'Archive' : 'Delete'
      return of > 1 ? `${word} ${n}` : word
    },
    no: (n: number) => (n === 1 ? 'Keep it' : 'Keep them'),
    toCloud: 'Go on with a cloud model?',
    toCloudWhy: (model: string, service: string) => `${model} runs online. New messages, attachments and project files can go to ${service}. Local replies stay on this device.`,
    toCloudNew: (model: string, service: string) => `${model} runs online. This first message goes to ${service} and leaves your PC.`,
    model: 'Model',
    first: 'First message',
    toCloudYes: 'Use it',
    autoTitle: 'Turn on automatic updates?',
    autoWhy: 'Prometheus will download new versions and can install them the next time it opens.',
    autoYes: 'Turn on',
    autoNo: 'Keep off',
    memoryCloud: 'Let cloud models read what Prometheus remembers?',
    memoryCloudWhy: 'What it remembers about you then goes to the online service of a cloud model with each question. Until now it stayed on your PC.',
    memoryCloudYes: 'Allow',
    memoryCloudNo: 'Keep it here',
  },
}
