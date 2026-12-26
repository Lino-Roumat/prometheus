// The words about what Prometheus remembers.

import type { MemoryStep } from '../types'
import { when } from './projects'

/** The same day words, as they are written in the middle of a sentence. */
const day = (time: number) => when(time).replace(/^(Today|Yesterday|Last)/, (w) => w.toLowerCase())

export const memory = {
  title: 'Memory',
  about: 'Useful facts kept between chats.',

  // in a chat
  step: (s: MemoryStep) => {
    if (s.act === 'forgot') return s.undone ? 'Put back in memory' : 'Removed from memory'
    return s.undone ? 'Removed from memory' : 'Saved to memory'
  },
  /** Beside Nano, for a moment. */
  now: (s: MemoryStep) => (s.act === 'forgot' ? 'Removing from memory' : 'Saving to memory'),
  undo: 'Undo',
  left: (n: number) => `There is more in memory than this model can read at once, so the ${n === 1 ? 'oldest fact was' : `${n} oldest facts were`} left out of this answer.`,

  // in Settings
  on: 'Remember things',
  onAbout: 'It learns in chats with local models, tells you each time, and you can undo it.',
  offAbout: 'Off. What it already remembers is kept, but not used.',
  cloud: 'Share with cloud models',
  cloudAbout: 'When off, Prometheus stops adding saved memories to online requests. Previous online messages may still contain them.',
  cloudOnAbout: 'On. Cloud models receive what it remembers with each question.',
  list: 'What it remembers',
  facts: (n: number) => (n === 1 ? '1 fact' : `${n} facts`),
  open: 'Open',

  // its page
  localOnly: 'Only your local models can read this.',
  everyone: 'Your local and cloud models can read this.',
  paused: 'Memory is off, so no model reads this.',
  change: 'Change',
  find: 'Find in memory',
  add: 'Add something',
  groups: {
    you: ['About you', 'Used in every chat.'],
    answers: ['How you like answers', 'Used in every chat.'],
    project: ['Projects', 'Used only inside that project.'],
  },
  from: (chat: string | null, time: number) => (chat === null ? `From a chat you deleted, ${day(time)}` : `From “${chat}”, ${day(time)}`),
  byYou: (time: number) => `Added by you, ${day(time)}`,
  edit: 'Edit',
  remove: 'Delete',
  words: 'What to remember',
  hint: 'What should Prometheus remember?',
  where: 'Where it counts',
  none: 'Nothing here.',
  empty: 'Nothing yet. Prometheus adds useful facts while you chat with a local model, and you can add some yourself.',
  removeAll: 'Delete everything',
  removeAllAsk: 'Delete everything Prometheus remembers? It may remain in daily and pre-update backups.',
  removeAllYes: 'Yes, delete it all',
  removed: 'Deleted from memory',
}
