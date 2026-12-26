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
    more: ['Max: all that your model has in it', 'Choose Max under “Reasoning effort”. Your model answers the question 8 times, compares, improves the best answer, and looks for mistakes until it finds none.'],
    tries: ['It tries out what it makes', 'With Max, pages and games are opened and their buttons and keys pressed before you get them. The ones that break are repaired or left out.'],
    time: ['Give it time', 'Max can take minutes or hours. Go on with something else: your PC stays awake. Press Stop whenever you want the best answer so far.'],
    agree: ['Max chooses better', 'When several of its 8 answers come to the same result, Max now counts them together. So a right answer is lost less often.'],
  },

  files: {
    online: ['Switching to an online model', 'After a local reply, online chat starts with your next message. You can still read earlier messages here. Include any details you want the new model to see.'],
    history: ['Your export keeps more', 'When you export your data in Settings, the ZIP now includes earlier versions of project files and values saved inside interactive files.'],
    read: ['Read a long file to the end', 'Prometheus can now pick up where it left off, even in the middle of a long line. When you preview a web page, it finds scripts and styles in the right folders.'],
    /** What the picture shows. */
    names: ['roadmap.html', 'Act 1.md', 'Act 2.md'],
  },
} as const
