// New versions of Prometheus.

export const updates = {
  label: 'Prometheus updates',
  idle: 'New versions come by themselves.',
  idleOff: 'You choose when to look for new versions.',
  check: 'Check for updates',
  checking: 'Checking…',
  current: 'This is the newest version.',
  fetching: (v: string, percent: number) => `Getting version ${v} · ${percent}%`,
  ready: (v: string) => `Version ${v} is ready. Prometheus closes for a few seconds and opens again by itself.`,
  restart: 'Restart to update',
  restarting: 'Restarting…',
  itself: 'Update by itself',
  itselfAbout: 'Gets new versions from GitHub in the background. They go in when you restart Prometheus. Turned off, it asks GitHub only when you do.',
  done: (v: string) => `Prometheus is now version ${v}.`,
  whatsNew: 'What’s new',
  failed: (v: string) => `Version ${v} could not be installed. Nothing was lost. Choose “Restart to update” to try again.`,
}
