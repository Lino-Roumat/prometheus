import { useState } from 'react'
import { Row } from '../settings/SettingsPage'
import { attempt } from '../store'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Ask, Button } from '../ui/parts'
import { leave } from './door'
import { HomeScreen } from './HomeScreen'

const t = text.phone.settings

/** The phone itself: its connection to the PC, and its icon. */
export function ThisPhone() {
  const [asking, setAsking] = useState(false)
  // everything of this phone goes, and the page that says how to add it again comes
  const go = async () => {
    if ((await attempt(leave().then(() => true))) === null) return
    localStorage.clear()
    location.replace('/')
  }
  return (
    <>
      <Row name={text.phone.pc} about={`${text.phone.connected}. ${t.pcAbout}`} lead={<Icon name="pc" />}>
        <Button onClick={() => setAsking(true)}>{t.disconnect}</Button>
      </Row>
      <HomeScreen />
      {asking && <Ask title={t.disconnectAsk} about={t.disconnectAbout} yes={t.disconnect} onYes={() => void go()} onClose={() => setAsking(false)} />}
    </>
  )
}
