// Words for Max: a model that goes over a question again and again before it answers.

export const max = {
  first: 'Writing a first answer',
  trying: (n: number, of: number) => `Trying again, attempt ${n} of ${of}`,
  tried: (n: number, of: number) => `Attempt ${n} of ${of}`,
  nothing: (n: number, of: number) => `Attempt ${n} of ${of} came to nothing`,
  comparing: 'Comparing the answers',
  compared: 'Compared the answers',
  improving: 'Working on the best answer',
  improved: 'Worked on the best answer',
  checking: (n: number) => `Looking for mistakes, round ${n}`,
  checked: (n: number) => `Looked for mistakes, round ${n}`,
  reviewing: (n: number) => `Going over its work, round ${n}`,
  reviewed: (n: number) => `Went over its work, round ${n}`,
  noUse: 'This gave nothing it could use.',
  opening: (n: number) => (n === 1 ? 'Trying out what it made' : `Trying out ${n} versions of what it made`),
  opened: (n: number, broken: number) => `${n === 1 ? 'Tried out what it made' : `Tried out ${n} versions of what it made`}, ${broken === 0 ? 'no errors' : broken === 1 ? '1 with errors' : `${broken} with errors`}`,
  notOpened: 'Could not try out what it made',
  calculating: 'Calculating',
  calculated: 'Calculated',
  miscalculated: 'A calculation went wrong',
  hint: 'Max can take minutes or hours. Press Stop at any time to get the best answer so far.',
}

/** What is wrong with a page, for the model that made it. */
export const tryOut = {
  inLine: (words: string, line: string) => `${words} (in the line: ${line})`,
  stuck: 'The page hung: it is caught in an endless loop, or never finished loading.',
  empty: 'The page stayed empty. Nothing can be seen on it, also after its buttons and keys were pressed.',
  missed: 'A change had no clear place: its SEARCH lines are not in the file exactly like that, so nothing was changed.',
}
