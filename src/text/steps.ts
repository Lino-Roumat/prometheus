export const steps = {
  working: 'Working',
  worked: 'Used a tool',
  failed: 'Tried something that didn’t work',
  stopped: 'stopped',
  earlier: (n: number) => (n === 1 ? 'Show 1 earlier step' : `Show ${n} earlier steps`),
}
