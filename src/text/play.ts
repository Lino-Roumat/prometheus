// The words for what the agent made and the person opens with Play: see src/play.

export const play = {
  title: 'Apps',
  label: 'What you can open',
  play: 'Play',
  close: 'Close',
  playIt: (name: string) => `Play ${name}`,
  closeIt: (name: string) => `Close ${name}`,
  starting: 'Opening',
  open: 'It is open',
  how: (typed: boolean, internet: boolean) => `Opens in ${typed ? 'a text window' : 'its own window'}${internet ? ' and can use the internet' : ''}`,
  onPc: 'Press Play on your PC',
  /** In the list of steps. */
  making: 'Getting the Play button ready',
  made: (name: string) => `Made a Play button for ${name}`,
  notMade: 'Could not make a Play button',
  trouble: 'It did not work.',
  repair: 'Ask to repair it',
  /** What the model is asked. */
  repairAsk: (name: string, words: string) => `I pressed Play for “${name}” and it did not work.${words ? ` It says:\n\n\`\`\`\n${words.replaceAll('```', '')}\n\`\`\`` : ' It closed by itself and said nothing.'}\n\nFind the cause and repair it.`,
}
