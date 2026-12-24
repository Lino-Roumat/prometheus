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

  projects: {
    main: ['Projects that work with you', 'A project now has one main chat. Say there what you want to make, and Prometheus shares the work out to threads.'],
    start: ['You decide what starts', 'Ask for something with several parts, and you see a list first. Leave out what you don’t want. Nothing begins without you.'],
    results: ['The results come back', 'Each thread shows how far it is. When all of them are done, the main chat puts everything together for you.'],
    branch: ['Try another idea', '“Branch from here”, under any answer, opens a new chat with everything up to that point. The original stays as it is.'],
    /** What the pictures show. */
    model: 'Qwen 3.5',
    threads: [
      ['Act one', 'Write how the hero leaves home.'],
      ['Act two', 'Write the journey, and what goes wrong.'],
      ['Act three', 'Write the last fight and the ending.'],
    ],
    question: 'How does act one begin?',
    answer: 'In act one, the hero finds a map in the old lighthouse and leaves home the same night.',
  },
} as const
