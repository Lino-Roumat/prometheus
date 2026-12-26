// Every word on the screen. Another language is another file with the same names.

import { agent } from './agent'
import { archive } from './archive'
import { cards } from './cards'
import { creations } from './creations'
import { files } from './files'
import { links } from './links'
import { github } from './github'
import { inside as insideWords } from './inside'
import { max } from './max'
import { memory } from './memory'
import { panel } from './panel'
import { phone } from './phone'
import { play } from './play'
import { projects } from './projects'
import { split } from './split'
import { threads } from './threads'
import { tour } from './tour'
import { tryOut } from './max'
import { updates } from './updates'
import { web } from './web'
import { steps } from './steps'
import { stuck } from './stuck'

const seconds = (ms: number) => {
  const s = Math.max(1, Math.round(ms / 1000))
  if (s < 60) return s === 1 ? '1 second' : `${s} seconds`
  const m = Math.floor(s / 60)
  return `${m} min ${s % 60} s`
}
const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`

export const en = {
  agent,
  archive,
  cards,
  creations,
  files,
  links,
  github,
  did: insideWords,
  max,
  tryOut,
  memory,
  panel,
  phone,
  play,
  projects,
  split,
  threads,
  tour,
  updates,
  web,
  steps,
  stuck,
  app: 'Prometheus',
  close: 'Close',
  cancel: 'Cancel',
  save: 'Save',
  copy: 'Copy',
  copied: 'Copied',
  openLink: 'Open link',
  copyLink: 'Copy link',
  /** Of a zip: the files that can be read, and all of them. */
  inside: ([read, all]: [number, number]) => (read === all ? count(all, 'file') : `${read} of ${count(all, 'file')}`),
  minimize: 'Minimize',
  maximize: 'Maximize',

  side: {
    label: 'Main',
    newChat: 'New chat',
    search: 'Search',
    settings: 'Settings',
    pinned: 'Pinned',
    recent: 'Recent chats',
    empty: 'Your chats will appear here.',
    more: (title: string) => `Options for ${title}`,
    rename: 'Rename',
    pin: 'Pin',
    unpin: 'Unpin',
    remove: 'Delete',
    removeAsk: 'Delete this chat?',
    removeAbout: (title: string) => `“${title}” will be gone for good, with everything made in it. It can remain in daily and pre-update backups.`,
    name: 'Chat name',
    busy: 'Answering',
  },

  search: {
    title: 'Search your chats',
    placeholder: 'Search your chats',
    none: 'Nothing found. Try fewer or other words.',
  },

  home: {
    title: ['What are we', 'making today?'],
    placeholder: 'Ask anything',
    recent: 'Pick up where you left off',
  },

  box: {
    cloudStart: 'The online model starts here. It can see your new message, new attachments and project files. Earlier messages stay on this device.',
    placeholder: 'Reply',
    label: 'Your message',
    send: 'Send',
    stop: 'Stop',
    remove: (name: string) => `Remove ${name}`,
    reading: 'Reading the file',
    effort: 'Reasoning effort',
    model: 'Choose a model',
    noModel: 'Choose a model',
    drop: 'Drop files to add them',
  },

  efforts: {
    off: ['Off', 'Answers straight away'],
    on: ['On', 'Thinks before it answers'],
    low: ['Low', 'A quick think first'],
    medium: ['Medium', 'Good for most questions'],
    high: ['High', 'Slower, for hard problems'],
    max: ['Max', 'Up to 40 rounds, can take hours'],
  },

  place: { local: 'Local', cloud: 'Cloud' },

  models: {
    find: 'Find a model',
    local: 'Local, on this PC',
    cloud: 'Cloud',
    favourites: 'Favourites',
    favourite: (name: string) => `Add ${name} to favourites`,
    unfavourite: (name: string) => `Remove ${name} from favourites`,
    none: 'No model has that name.',
    empty: 'No models yet',
    emptyAbout: 'Install Strata, Ollama, LM Studio or llama.cpp, or connect an online service.',
    openSettings: 'Open settings',
    looking: 'Looking for your models',
    rename: (name: string) => `Rename ${name}`,
    renameTitle: 'Rename model',
    shownAs: 'Display name',
    restore: 'Leave blank to restore the original name.',
  },

  chat: {
    phases: {
      waiting: 'Waiting for its turn',
      opening: 'Opening the model app',
      loading: 'Loading the model',
      reading: 'Reading',
    },
    behind: (title: string) => `Waiting for “${title}” to finish`,
    thinking: 'Thinking',
    answering: 'Answering',
    worked: (ms: number) => `Worked for ${seconds(ms)}`,
    thoughts: 'Its thoughts',
    showSteps: 'Show steps',
    hideSteps: 'Hide steps',
    stopped: 'Stopped',
    interrupted: 'Interrupted when Prometheus closed',
    failed: 'Something went wrong',
    again: 'Try again',
    copyAnswer: 'Copy answer',
    copyQuestion: 'Copy question',
    edit: 'Edit question',
    editSend: 'Send',
    versions: (n: number, of: number) => `${n} of ${of}`,
    older: 'Previous version',
    newer: 'Next version',
    leftOut: (n: number) => `This chat is longer than the model’s memory, so ${n === 1 ? 'the oldest message was' : `the ${n} oldest messages were`} left out of this answer.`,
    latest: 'Go to the latest message',
    more: 'Show everything',
    less: 'Show less',
  },

  usage: {
    title: 'Token usage',
    speed: (n: string) => `${n} tokens/s`,
    perSecond: 'tokens per second',
    amount: (n: number, guessed: boolean) => `${guessed ? '≈' : ''}${n.toLocaleString('en')}`,
    of: (part: string, whole: number) => `${part} / ${whole.toLocaleString('en')}`,
    context: 'Context used',
    room: 'There is room for a longer conversation.',
    full: 'The memory is nearly full. Older rounds are shortened from here on.',
    used: 'Tokens used',
    usedAbout: (given: string, written: string) => `Grey is what you and the project gave: ${given}. Blue is what the model wrote: ${written}.`,
    worked: 'Worked for',
    thought: 'Thought for',
    seconds: (ms: number) => `${(ms / 1000).toFixed(1)} s`,
    estimated: '≈ means estimated, because the model app did not say.',
  },

  settings: {
    title: 'Settings',
    look: 'Look',
    lookAbout: 'How Prometheus appears on your screen.',
    theme: 'Theme',
    themeAbout: 'Light, dark, or whatever Windows uses.',
    themes: { light: 'Light', dark: 'Dark', windows: 'Same as Windows' },
    size: 'Text size',
    sizeAbout: 'Changes chats and menus.',
    sizes: { small: 'Small', medium: 'Medium', large: 'Large' },
    animate: 'Animate Nano',
    animateAbout: 'Turn off to keep it still.',
    showWork: 'Show work while answering',
    showWorkAbout: 'Show its thoughts and steps as the model works. Click its status to show or hide them anytime.',
    models: 'Models',
    modelsAbout: 'Prometheus finds the model apps on this PC by itself.',
    noApps: 'No model app found',
    noAppsAbout: 'It looks for Strata, Ollama, LM Studio and llama.cpp. Install or open one, then look again.',
    lookAgain: 'Look again',
    running: (n: number) => `Running, ${count(n, 'model')}`,
    loaded: (name: string) => `Running, ${name} is loaded`,
    closed: 'Installed, not running',
    locked: 'Running, but it asks for a key',
    connected: (n: number) => `Connected, ${count(n, 'model')} in your list`,
    start: 'Start',
    starting: 'Starting',
    stop: 'Stop',
    stopAbout: 'Unloads the model to free your graphics card',
    enterKey: 'Enter key',
    choose: 'Choose models',
    other: 'Another online service',
    otherAbout: 'OpenRouter, OpenAI, Grok and others, with your own key.',
    add: 'Add',
    model: 'Model for new chats',
    modelAbout: 'You can change it in any chat.',
    effort: 'Reasoning effort for new chats',
    effortAbout: 'Higher takes longer and suits harder problems.',
    data: 'Your data',
    dataAbout: 'Saved in one folder on this PC.',
    copies: 'Daily copy',
    copiesAbout: (day: string | null) => (day ? `Last one ${day}. Up to seven daily and two pre-update copies are kept.` : 'The first one is being made.'),
    openFolder: 'Open folder',
    export: 'Take everything with you',
    exportAbout: 'Includes chats, memory, projects, saved file versions and app data. For PDFs and ZIP files, only extracted content is saved. Linked folders are excluded.',
    exportDo: 'Export',
    exported: (n: number) => `Saved ${count(n, 'chat')}.`,
    about: 'About',
    version: (v: string) => `Prometheus ${v}`,
  },

  connect: {
    title: 'Connect an online service',
    another: 'Another',
    name: 'Name',
    url: 'Address',
    urlHint: 'It usually ends with /v1',
    key: 'Key',
    keyHint: 'Kept in the Windows password store on this PC.',
    getKey: (name: string) => `Get a key from ${name}`,
    connect: 'Connect',
    connecting: 'Checking the key',
    warning: 'What you write to a cloud model leaves this PC.',
    appTitle: (name: string) => `Key for ${name}`,
    appAbout: (name: string) => `${name} was set up to ask for a key. You can find it in its own settings.`,
  },

  pick: {
    title: (name: string) => `Models from ${name}`,
    about: 'Only the ones you choose appear in your model list.',
    find: 'Find a model',
    freeOnly: 'Free only',
    free: 'Free',
    none: 'No model matches.',
    done: 'Done',
    key: 'Change key',
    disconnect: 'Disconnect',
    disconnectAsk: (name: string) => `Disconnect ${name}?`,
    disconnectAbout: 'Its key is removed from this PC. Your chats stay.',
  },
}

export type Text = typeof en
