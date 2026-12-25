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

  filing: {
    open: ['Open the files of a project', 'Click a file in a project, and you see it the way it is meant to look. Pages really run, and Prometheus can open them beside the chat.'],
    ask: ['Ask to see a file, or to change it', 'Write “Show me the roadmap”, or say what should be different. Prometheus changes the file and saves it. Undo takes that back.'],
    anew: ['Your answers, then a new answer', 'When Prometheus asks you something, what you chose stays at the end of that answer. It goes on with your choices in a new one.'],
    /** What the pictures show. */
    files: ['roadmap.html', 'Act 1.md', 'Act 2.md'],
    asked: 'Add an act 3 to the roadmap',
    before: 'One thing before I write act 3:',
    question: 'Where does act 3 take place?',
    choices: ['In the village', 'In the castle'],
    goesOn: 'Act 3 begins at the gate of the castle, where the hermit is waiting.',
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
} as const
