// The words around the files of a project that a model shows or changes: see src/files.

const lines = (n: number) => `${n} ${n === 1 ? 'line' : 'lines'}`

export const files = {
  /** Beside Nano and in the list of steps. */
  opening: (name: string) => `Opening ${name}`,
  showed: (name: string) => `Showed you ${name}`,
  notShown: 'Could not find the file',
  changing: (name: string) => `Changing ${name}`,
  changed: (name: string) => `Changed ${name}`,
  same: (name: string) => `${name} was like that already`,
  notChanged: (name: string) => `Could not change ${name || 'the file'}`,
  /** On the card of a file. */
  kinds: { picture: 'Picture', zip: 'Zip', pdf: 'PDF', text: 'Text', web: 'Page', diagram: 'Diagram', code: 'Code', document: 'Document' },
  lines: (added: number, removed: number) => `Changed and saved: ${[added && `${lines(added)} added`, removed && `${lines(removed)} removed`].filter(Boolean).join(', ')}`,
  undone: 'The change was taken back',
  gone: 'No longer in the project',
  goneMade: 'No longer there',
  undo: 'Undo',
  open: (name: string) => `Open ${name}`,
}
