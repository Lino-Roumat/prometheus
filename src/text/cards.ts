// The words of the cards that ask the person something: questions with choices, and quizzes.

const questions = (n: number, one = 'a question') => (n === 1 ? one : `${n} questions`)

export const cards = {
  at: (n: number, of: number) => `${n} of ${of}`,

  ask: {
    label: 'Has a question for you',
    several: 'Choose as many as you like.',
    suggested: 'Suggested',
    own: 'Something else',
    ownBox: 'Your own answer',
    back: 'Back',
    decide: 'You decide',
    next: 'Next',
    send: 'Send',
    instead: 'Or answer in your own words',
    answers: 'Your answers',
    left: 'Left to Prometheus',
    /** Where the answer goes on after Prometheus was closed. */
    goesOn: 'You answered the questions, so Prometheus goes on.',
  },

  quiz: {
    label: 'Quiz',
    question: (n: number, of: number) => `Question ${n} of ${of}`,
    right: 'Right',
    wrong: 'Not quite',
    next: 'Next',
    end: 'See how you did',
    score: (right: number, of: number) => `${right} of ${of} right`,
    praise: (right: number, of: number) => (right === of ? 'You know all of it.' : right * 2 >= of ? 'Good work.' : 'A good start.'),
    you: (words: string) => `You chose ${words}`,
    explain: 'Explain what I missed',
    more: 'More questions',
    /** What these two buttons say in the chat. */
    explainAsk: 'Explain the questions I got wrong.',
    moreAsk: 'Give me another quiz with new questions, a little harder.',
  },

  steps: {
    asking: 'Asking you something',
    asked: (n: number) => `Asked you ${questions(n)}`,
    notAsked: 'Could not ask you something',
    making: 'Making a quiz',
    made: (n: number) => `Made a quiz with ${questions(n, 'one question')}`,
    notMade: 'Could not make the quiz',
  },
}
