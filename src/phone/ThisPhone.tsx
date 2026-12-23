import { useState } from 'react'
import { Row } from '../settings/SettingsPage'
import { shell } from '../host'
import { attempt, useApp } from '../store'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Ask, Button } from '../ui/parts'
import { app, newer, NEWEST_APP, tellApp } from './app'
import { leave } from './door'
import { HomeScreen } from './HomeScreen'

const t = text.phone.settings

/** The app has a version of its own. It changes seldom, because the screens come from the PC. */
function TheApp() {
  const pc = useApp((s) => s.version)
  const get = <Button onClick={() => void attempt(shell('open_link', { url: NEWEST_APP }))}>{t.getApp}</Button>
  if (!app) return <Row name={t.app} about={t.appNew} lead={<Icon name="phone" />}>{get}</Row>
  const old = newer(pc, app.version)
  return <Row name={t.app} about={old ? t.appOld(app.version) : t.appNow(app.version)} lead={<Icon name="phone" />}>{old && get}</Row>
}

/** The phone itself: its connection to the PC, and its icon. */
export function ThisPhone() {
  const [asking, setAsking] = useState(false)
  // everything of this phone goes, and the page that says how to add it again comes
  const go = async () => {
    if ((await attempt(leave().then(() => true))) === null) return
    localStorage.clear()
    if (app) tellApp({ do: 'forget' })
    else location.replace('/')
  }
  return (
    <>
      <Row name={text.phone.pc} about={`${text.phone.connected}. ${t.pcAbout}`} lead={<Icon name="pc" />}>
        <Button onClick={() => setAsking(true)}>{t.disconnect}</Button>
      </Row>
      <TheApp />
      <HomeScreen />
      {asking && <Ask title={t.disconnectAsk} about={t.disconnectAbout} yes={t.disconnect} onYes={() => void go()} onClose={() => setAsking(false)} />}
    </>
  )
}
