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

  thinking: {
    open: ['Thoughts in one press', 'Press Thinking and you read what the model thinks, between the steps it takes. Once it is done, the same is under “Worked for”. On your phone too.'],
    /** What the picture shows. */
    asked: 'When is the next full moon?',
    thoughts: ['The date changes every month, so I should look it up instead of guessing.', 'Two pages agree on the date. The time depends on where the person lives, so I will name the time zone.'],
    search: 'next full moon',
    found: ['Moon phases', 'Moon calendar'],
  },

  doing: {
    ask: ['Ask, and Prometheus does it', 'Start a project, rename a chat, switch the model or change a setting: say it in any chat. It is done right away, and Undo takes it back.'],
    sure: ['You decide what goes', 'Ask Prometheus to tidy up, and it shows you the list first. What you archive leaves your lists but is never lost: you find it in Settings.'],
    play: ['Press Play', 'When Prometheus has made an app or a game in your project’s folder, this button opens it. If it fails, one button asks for a repair.'],
    unpack: ['Give a project a whole zip', 'Drop a zip into a chat of a project and ask for it to be unpacked. Everything in it goes into the folder, pictures and sounds too.'],
    /** What the pictures show. */
    asked: 'Make a project for my garden and use the dark theme',
    project: 'Garden',
    old: ['Printer does not print', 'Old printer trouble'],
    make: 'Make me a little snake game',
    game: 'Snake',
    zip: 'forest-pictures.zip',
    unpackIt: 'Unpack this and use the pictures in the game',
    files: ['pictures/tree.png', 'pictures/fox.png', 'sounds/wind.mp3'],
  },

  changes: {
    point: ['Point at what should change', 'Open something Prometheus made for you and press this button. Click the part you mean, or select words in a document, and say what you want.'],
    quick: ['Small changes are quick', 'The model now writes only the part that changes, not the whole thing again. So you wait less, and the rest stays exactly as it was.'],
    /** What the pictures show. */
    title: 'The Lighthouse',
    story: 'The lamp went out at midnight. Somebody has to climb the stairs.',
    button: 'Climb',
    ask: 'Make it bigger and orange',
  },
} as const
