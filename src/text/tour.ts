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
    agree: ['Max chooses better', 'When several of its 8 answers come to the same result, Max now counts them together. So a right answer is lost less often.'],
  },

  projects: {
    all: ['Deleting a project deletes all of it', 'Its chats, creations, files, instructions and memory now go with it. Before you confirm, you see what goes. A linked folder on your PC always stays.'],
    /** The project in the picture. */
    sample: 'Old game',
  },

  files: {
    read: ['Read a long file to the end', 'Prometheus can now pick up where it left off, even in the middle of a long line. When you preview a web page, it finds scripts and styles in the right folders.'],
    /** What the picture shows. */
    names: ['roadmap.html', 'Act 1.md', 'Act 2.md'],
  },
} as const
