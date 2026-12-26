// Words about searching the web.

const count = (n: number, one: string) => `${n} ${n === 1 ? one : `${one}s`}`
const hour = (ms: number) => new Date(ms).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })

export const web = {
  title: 'Web search',
  about: 'Free searches only. You are never charged.',
  /** The globe in the message box. */
  isOn: 'Web search is on',
  isOff: 'Web search is off',
  cannot: 'This model can’t search the web',
  on: 'On in new chats',
  onAbout: 'The globe in the message box changes it for one chat.',
  left: 'Free searches left (estimate)',
  leftAbout: (left: number, daily: number, again: number) => `${left} of ${daily} today. They start again at about ${hour(again)}.`,
  service: 'Where searches go',
  serviceAbout: (name: string) => `${name} finds and reads the pages, so it sees the words your model searches and the addresses it opens. The rest of your chat is not sent to it.`,

  searching: 'Searching the web',
  reading: 'Reading a page',
  searchingFor: (words: string) => `Searching for “${words}”`,
  searched: (words: string, n: number) => `Searched for “${words}”, ${n ? count(n, 'source') : 'nothing found'}`,
  read: (site: string) => `Read ${site}`,
  failed: (words: string) => (words ? `Could not search for “${words}”` : 'Could not search the web'),
  notRead: (site: string) => (site ? `Could not read ${site}` : 'Could not read a page'),
  usedUp: 'The free searches are used up for now, so this answer could not be fully checked on the web. Settings shows when they start again.',
  sources: 'Sources',
}
