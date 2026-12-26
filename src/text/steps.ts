export const steps = {
  working: 'Working',
  reused: (n: number) => n === 1 ? 'Reused one result' : `Reused ${n} results`,
  worked: 'Used a tool',
  failed: 'Tried something that didn’t work',
  stopped: 'stopped',
  earlier: (n: number) => (n === 1 ? 'Show 1 earlier step' : `Show ${n} earlier steps`),
}
