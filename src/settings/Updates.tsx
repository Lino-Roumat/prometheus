import { useState } from 'react'
import { asProblem, shell } from '../host'
import { useApp } from '../store'
import { explain, text } from '../text'
import { Button, Dialog } from '../ui/parts'

type Release = { version: string; size: number }
const t = text.settings.updates

/** Checking is always manual. The native side keeps the offer and chooses the download. */
export function Updates() {
  const version = useApp((s) => s.version)
  const busy = useApp((s) => s.busy.length > 0)
  const [offer, setOffer] = useState<Release | null>(null)
  const [checking, setChecking] = useState(false)
  const [installing, setInstalling] = useState(false)
  const [confirm, setConfirm] = useState(false)
  const [message, setMessage] = useState(t.idle)

  async function check() {
    setChecking(true)
    setMessage(t.checking)
    try {
      const next = await shell<Release | null>('check_update')
      setOffer(next)
      setMessage(next ? t.available(next.version, next.size) : t.current)
    } catch (e) {
      setMessage(explain(asProblem(e)).text)
    } finally {
      setChecking(false)
    }
  }

  async function install() {
    if (!offer || installing || busy) return
    setInstalling(true)
    try {
      await shell('install_update', { version: offer.version })
      setMessage(t.started)
    } catch (e) {
      setMessage(explain(asProblem(e)).text)
    } finally {
      setInstalling(false)
      setConfirm(false)
      setOffer(null)
    }
  }

  return (
    <div className="setting" role="group" aria-label={t.label}>
      <div>
        <b>{text.settings.version(version)}</b>
        <span className="muted" role="status">{message}</span>
      </div>
      {offer ? (
        <Button kind="main" onClick={() => setConfirm(true)}>{t.update}</Button>
      ) : (
        <Button disabled={checking} onClick={() => void check()}>{checking ? t.checking : t.check}</Button>
      )}
      {offer && confirm && (
        <Dialog title={t.title(offer.version)} onClose={() => setConfirm(false)} locked={installing}>
          <h2>{t.title(offer.version)}</h2>
          {installing ? <p role="status">{t.installing}</p> : (
            <>
              <p>{t.about}</p>
              <p className="muted">{t.unsigned}</p>
              {busy && <p role="status">{t.busy}</p>}
              <div className="actions">
                <Button autoFocus onClick={() => setConfirm(false)}>{text.cancel}</Button>
                <Button disabled={busy} kind="main" onClick={() => void install()}>{t.install}</Button>
              </div>
            </>
          )}
        </Dialog>
      )}
    </div>
  )
}
