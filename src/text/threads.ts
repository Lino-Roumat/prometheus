// The words about threads: the main chat of a project, the work it shares out, and branches.

const count = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`

export const threads = {
  title: 'Threads',
  new: 'New thread',
  newTitle: 'What should this thread be about?',
  newAbout: 'It knows the instructions and files of the project, but not what you said in the main chat.',
  newPlaceholder: 'Ask anything',
  none: 'Prometheus shares work out to threads when you ask for something with several parts. You can also start one yourself.',
  all: (n: number) => `Show all ${n}`,
  main: 'Main chat',
  mainAbout: 'This is the main chat of the project. When something has several parts, Prometheus can share the work out to threads. You see the list first, and nothing starts without your yes.',
  mainPlaceholder: 'What do you want to make?',
  cannot: (model: string) => `${model} can’t share work out to threads, because it can’t use tools.`,
  fresh: 'New main chat',
  freshAsk: 'Begin a new main chat?',
  freshAbout: 'The one you have now stays in your list of threads, with everything in it.',
  freshYes: 'Begin',
  /** What the old one is called then. */
  until: (now: Date) => `Main chat until ${now.toLocaleDateString('en', { day: 'numeric', month: 'long' })}`,
  stands: { asks: 'Needs you', failed: 'Didn’t work', working: 'Working', waiting: 'Waiting its turn', stopped: 'Stopped', done: 'Done' },
  /** On a phone, the line that leads to the list. */
  lead: 'Threads and files',
  sum: (n: number, asks: number, busy: number) => (asks ? `${asks} ${asks === 1 ? 'needs' : 'need'} you` : busy ? `${busy} working` : n ? count(n, 'thread') : 'Instructions, files, folder, GitHub'),

  branch: 'Branch',
  branchHere: 'Branch from here',
  branched: 'Branched from',
  branchedAbout: 'What you write below stays out of the original.',

  ask: {
    title: (n: number) => (n === 1 ? 'Start this thread?' : `Start these ${n} threads?`),
    why: (model: string, cloud: boolean) => (cloud ? `They work with ${model}, a cloud model.` : `They work with ${model} and take turns on your PC.`),
    back: 'What they find comes back here by itself.',
    take: (name: string) => `Include ${name}`,
    read: (name: string) => `What ${name} should do`,
    goesOn: 'Goes on in the thread that is there',
    start: (n: number) => `Start ${count(n, 'thread')}`,
    no: 'Not now',
  },

  given: 'Written by the main chat',
  started: 'Threads that were started',
  stopAll: 'Stop all',
  goOn: 'Go on',
  back: 'Back from the threads',
  notDone: (name: string) => `${name} did not finish`,

  steps: {
    giving: 'Sharing out the work',
    gave: (n: number) => `Started ${count(n, 'thread')}`,
    refused: 'Did not start any threads',
    couldNot: 'Could not start threads',
    reading: (name: string) => `Reading “${name}”`,
    read: (name: string) => `Read “${name}”`,
    notRead: (name: string) => `Could not read “${name}”`,
  },
}
