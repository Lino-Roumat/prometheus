// The words of the page with everything models made.

export const creations = {
  title: 'Creations',
  backTo: (project: string) => `Back to ${project}`,
  back: 'Back to your creations',
  find: 'Find a creation',
  which: 'What to show',
  all: 'All',
  /** The same words in the plural as `panel.kinds`. */
  groups: { web: 'Apps and pages', diagram: 'Diagrams', document: 'Documents', code: 'Code' },
  empty: 'Nothing here yet',
  emptyAbout: 'Ask any model for an app, a game, a chart, a diagram or a document. Everything it makes appears here.',
  none: 'Nothing here fits that.',
  start: 'Start a chat',
  looking: 'Looking through your chats',
  more: (name: string) => `Options for ${name}`,
  open: 'Open',
  toChat: 'Go to its chat',
  pin: 'Pin',
  unpin: 'Unpin',
  hide: 'Remove from here',
  hidden: (name: string) => `“${name}” is no longer listed here. It is still in its chat.`,
  undo: 'Undo',
  versions: (n: number) => (n > 1 ? `${n} versions` : ''),
}
