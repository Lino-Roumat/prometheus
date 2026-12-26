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

  max: {
    units: ['Max checks the units', 'Max now keeps votes for 5 minutes separate from votes for 5 hours. Signs, percentages and comparison symbols also count.'],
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

  files: {
    online: ['Switching to an online model', 'After a local reply, online chat starts with your next message. You can still read earlier messages here. Include any details you want the new model to see.'],
    history: ['Your export keeps more', 'When you export your data in Settings, the ZIP now includes earlier versions of project files and values saved inside interactive files.'],
    /** What the picture shows. */
    names: ['roadmap.html', 'Act 1.md', 'Act 2.md'],
  },
} as const
