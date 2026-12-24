// The words about what the person put away.

export const archive = {
  title: 'Archive',
  about: 'What you put away. It is out of your lists, and nothing of it is lost.',
  open: 'Open the archive',
  link: (n: number) => `Archive (${n})`,
  put: 'Archive',
  back: 'Bring back',
  backOne: (name: string) => `Bring back ${name}`,
  remove: (name: string) => `Delete ${name}`,
  gone: (name: string) => `“${name}” is in the archive.`,
  undo: 'Undo',
  is: 'In the archive',
  chat: 'This chat is in the archive. When you write in it, it comes back to your list.',
  project: 'This project is in the archive.',
  inProject: 'The project of this chat is in the archive.',
  groups: { chats: 'Chats', projects: 'Projects', creations: 'Creations' },
  empty: 'Nothing in the archive',
  emptyAbout: 'Choose Archive in the menu of a chat, a project or a creation to put it away here.',
  removeCreation: 'Delete this creation?',
  removeCreationAbout: (name: string) => `“${name}” leaves this list, and what was kept in it is gone for good. The answer that made it stays in its chat.`,
}
