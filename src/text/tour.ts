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
    more: ['Max: all that your model has in it', 'Choose Max under “Reasoning effort”. Your model answers the question 8 times, compares, improves the best answer, and looks for mistakes until it finds none.'],
    tries: ['It tries out what it makes', 'With Max, pages and games are opened and their buttons and keys pressed before you get them. The ones that break are repaired or left out.'],
    time: ['Give it time', 'Max can take minutes or hours. Go on with something else: your PC stays awake. Press Stop whenever you want the best answer so far.'],
  },

  asking: {
    ask: ['Prometheus asks, you click', 'When something matters for a bigger piece of work, Prometheus asks first. Click what fits, say it in your own words, or let it decide.'],
    quiz: ['Ask for a quiz', 'Write “Give me a quiz on China” in any chat. Each click shows at once what is right and why, and at the end you see how you did.'],
    /** What the pictures show. */
    which: 'Which game shall we build?',
    games: [['Lantern Cave', 'Explore a cave while your light runs out'], ['Tiny Harbour', 'Sort the boats before they crash']],
    china: 'China',
    river: { question: 'What is the longest river in China?', choices: ['Yellow River', 'Yangtze', 'Pearl River'], right: 1, why: 'The Yangtze is about 6,300 km long.' },
  },

  updating: {
    drafts: ['Your drafts come back after an update', 'Even when you update from your phone, Prometheus waits for your PC to save your drafts. Send or remove unsent attachments before restarting.'],
    /** What the picture shows. */
    version: '1.19.0',
  },
} as const
