import { field, value, type Kind } from '../steps/field'
import { text } from '../text'
import type { Step } from '../types'

const t = text.did

export const namesOf = (s: Step): string[] => ((value(s, 'names') as unknown[] | undefined) ?? []).filter((n): n is string => typeof n === 'string' && n !== '')

/** What was done, in a few words. */
export function doneIn(s: Step): string {
  const [what, to] = [field(s, 'what') ?? '', field(s, 'to') ?? '']
  switch (field(s, 'did')) {
    case 'add': return what === 'file' && field(s, 'place') ? t.addedTo(field(s, 'place')!) : t.added[what] ?? text.steps.worked
    case 'remove': return t.removed(what, field(s, 'how') ?? '', namesOf(s).length)
    default: return what === 'update' ? t.version(namesOf(s)[0] ?? '') : what === 'setting' ? `${t.setting(namesOf(s)[0] ?? '')}: ${t.value(to)}` : t.changed(what, field(s, 'field') ?? '', to)
  }
}

function line(s: Step): string {
  if (s.state === 'refused') return t.refused
  if (s.state === 'failed') return value(s, 'go') ? t.yours : t.notDone
  return value(s, 'same') ? (field(s, 'what') === 'update' ? t.newest : t.same) : value(s, 'undone') ? `${doneIn(s)}. ${t.undone}` : doneIn(s)
}

const doing = (now: string): Kind => ({
  mood: 'run',
  now: () => now,
  line,
  more: (s) => (field(s, 'words') ? text.agent.steps.youSaid(field(s, 'words')!) : namesOf(s).length > 1 ? namesOf(s).join('\n') : null),
})

/** How the steps look with which a model does things in Prometheus, by the name of the tool. */
export const insideKinds: Record<string, Kind> = {
  look_in_prometheus: { mood: 'search', now: (s) => t.now.look(field(s, 'what') ?? ''), line: (s) => (s.state === 'failed' ? t.notDone : t.looked(field(s, 'what') ?? '')) },
  add_to_prometheus: doing(t.now.add),
  change_in_prometheus: { ...doing(t.now.change), now: (s) => (field(s, 'what') === 'update' ? t.now.update : t.now.change) },
  remove_from_prometheus: doing(t.now.remove),
}
