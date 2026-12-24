import { useSyncExternalStore } from 'react'
import { Row } from '../settings/SettingsPage'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import { app } from './app'

const t = text.phone.welcome

/** What the browser hands over when it can put the page on the home screen. */
type Offer = Event & { prompt(): Promise<unknown> }

let offer: Offer | null = null
let done = false
const watchers = new Set<() => void>()
const tell = () => watchers.forEach((w) => w())

/** Listens from the very start, because the browser says it only once. */
export function watchHomeScreen() {
  window.addEventListener('beforeinstallprompt', (e) => {
    e.preventDefault()
    offer = e as Offer
    tell()
  })
  window.addEventListener('appinstalled', () => {
    offer = null
    done = true
    tell()
  })
}

/** Whether it was opened from the home screen already. */
const opened = () => !!app || matchMedia('(display-mode: standalone)').matches

export function HomeScreen() {
  const now = useSyncExternalStore((w) => (watchers.add(w), () => watchers.delete(w)), () => (done ? 'done' : offer ? 'offer' : 'byHand'))
  if (opened()) return null
  return (
    <Row name={t.home} about={now === 'done' ? t.homeDone : now === 'offer' ? t.homeAbout : t.homeByHand} lead={<Icon name="phone" />}>
      {now === 'offer' && <Button onClick={() => void offer?.prompt()}>{t.add}</Button>}
    </Row>
  )
}
