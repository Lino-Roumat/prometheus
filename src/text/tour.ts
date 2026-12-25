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

  asking: {
    ask: ['Prometheus asks, you click', 'When something matters for a bigger piece of work, Prometheus asks first. Click what fits, say it in your own words, or let it decide.'],
    quiz: ['Ask for a quiz', 'Write “Give me a quiz on China” in any chat. Each click shows at once what is right and why, and at the end you see how you did.'],
    /** What the pictures show. */
    game: 'Let’s make a small game',
    which: 'Which one shall we build?',
    games: [['Lantern Cave', 'Explore a cave while your light runs out'], ['Tiny Harbour', 'Sort the boats before they crash']],
    china: 'China',
    river: { question: 'What is the longest river in China?', choices: ['Yellow River', 'Yangtze', 'Pearl River'], right: 1, why: 'The Yangtze is about 6,300 km long.' },
  },

  updating: {
    drafts: ['Your drafts come back after an update', 'Even when you update from your phone, Prometheus waits for your PC to save your drafts. Send or remove unsent attachments before restarting.'],
    phone: ['Update your PC from your phone', 'When a new version is ready, your phone shows this button. Prometheus restarts on your PC, and your phone comes back by itself.'],
    ask: ['Or just ask for it', 'Write “update yourself” in any chat. Prometheus looks for a new version, gets it, and puts the button under its answer.'],
    /** What the pictures show. */
    asked: 'Update yourself',
    version: '1.19.0',
  },
} as const
