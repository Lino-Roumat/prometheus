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

  changes: {
    point: ['Point at what should change', 'Open something Prometheus made for you and press this button. Click the part you mean, or select words in a document, and say what you want.'],
    quick: ['Small changes are quick', 'The model now writes only the part that changes, not the whole thing again. So you wait less, and the rest stays exactly as it was.'],
    /** What the pictures show. */
    title: 'The Lighthouse',
    story: 'The lamp went out at midnight. Somebody has to climb the stairs.',
    button: 'Climb',
    ask: 'Make it bigger and orange',
  },

  itself: ['A tour with every update', 'From now on, each new version shows you what is new, right here in the app. You can take the tour again whenever you like.'],

  overview: {
    page: ['A whole project on one page', 'Open a project and you see all its conversations as a tree, what was made in them, and its files and instructions.'],
    deeper: ['Threads can start threads', 'A thread can share out its own work too. It shows you the list and asks you, each time. The tree shows what came from where.'],
    beside: ['Conversations side by side', 'On your PC, this button at the top puts two or three conversations next to each other, such as a thread and the main chat.'],
    aside: ['One sidebar on the right', 'It shows what belongs to the project, or to the chat you are in. Close it, and it stays closed until you want it back.'],
    /** What the pictures show. */
    threads: ['Act one', 'Act two', 'Act three'],
    deep: ['The storm', 'The letter'],
    said: ['Plan the three acts', 'Three threads are on it.', 'Make the storm longer', 'It now lasts the whole night.'],
    file: 'map.png',
    instructions: 'The hero is called Ada, and she never gives up.',
  },
} as const
