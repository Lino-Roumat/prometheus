// The words around linking a creation or a conversation to a question: see src/links.

export const links = {
  /** The button in the message box. */
  add: 'Add to your message',
  files: ['Add files', 'Pictures, PDFs, code or zips'],
  creation: ['Link a creation', 'Something a model made for you'],
  chat: ['Link a conversation', 'The model reads all of it'],
  pick: {
    creation: ['Link a creation', 'From any project, or from none. The model gets it as it is now.'] as const,
    chat: ['Link a conversation', 'From any project, or from none. The model gets it as it is now.'] as const,
  },
  find: { creation: 'Find a creation', chat: 'Find a conversation' },
  here: (project: string) => `In ${project}`,
  elsewhere: 'Everywhere else',
  looking: 'Looking through your conversations',
  nothing: 'Nothing has that name.',
  none: { creation: 'Nothing was made yet.', chat: 'There is no other conversation yet.' },
  /** On what was linked. */
  open: (name: string) => `Open ${name}`,
  /** Before something a local model wrote goes to an online one. */
  local: (name: string) => `A model on this PC wrote parts of “${name}”. When you send this, the online model can read it.`,
  /** In the side panel, on a version from another conversation. */
  from: (chat: string) => `Changed in “${chat}”`,
  toChat: 'Go there',
}
