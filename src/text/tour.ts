// The tours that show what is new. How to write one: ARCHITECTURE.md, "The tour of a version".

export const tour = {
  title: 'What’s new',
  about: 'A short tour of the newest versions.',
  take: 'Take the tour',
  from: (version: string) => `New in version ${version}`,
  at: (n: number, of: number) => `${n} of ${of}`,
  skip: 'Skip',
  back: 'Back',
  next: 'Next',
  done: 'Done',
  notes: 'Read more',

  agent: {
    read: ['Fewer repeated reads', 'When a model asks for the same file twice in one batch, Prometheus reads it once. Open the steps under an answer to see which results it reused.'],
    find: ['Pick up the search where it stopped', 'Your model can ask for the next set of matches in a big project. On long lines, it sees the part around the words it searched for.'],
    sample: 'recipe',
  },

  links: {
    shared: ['What one chat made, all can use', 'Every chat and thread of a project can now open what was made in the others, and change it. The change is there in all of them, with Undo.'],
    plus: ['Link creations and chats with +', 'The + in the message box now also links a creation or a whole conversation, from any project or from none.'],
    /** What the picture shows. */
    page: 'Harbour map',
  },

  projects: {
    all: ['Deleting a project deletes all of it', 'Its chats, creations, files, instructions and memory now go with it. Before you confirm, you see what goes. A linked folder on your PC always stays.'],
    /** The project in the picture. */
    sample: 'Old game',
  },
} as const
