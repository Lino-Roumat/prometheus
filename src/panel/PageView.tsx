import { useEffect, useMemo, useState } from 'react'
import { shell } from '../host'
import { onPhone } from '../phone/on'
import { chosenModel } from '../chosen'
import { attempt, useApp } from '../store'
import { text } from '../text'
import { Nano } from '../ui/Nano'
import { Button } from '../ui/parts'
import { useCreation, type Trouble } from './creation'
import type { usePointing } from './ChangeBar'
import type { Item } from './items'
import { usePanel } from './state'
import { wholePage, withKept, type Page } from './page'

const t = text.panel
type Pointing = ReturnType<typeof usePointing>

/** On a phone the seal needs something that only some browsers have, see phone/src/seal.rs. */
const canSeal = !onPhone || 'trustedTypes' in window

/** Something in it went wrong, with a way to have the model repair it. */
function Repair({ title, trouble, lines, repairs }: { title: string; trouble: Trouble; lines: string; repairs: boolean }) {
  const [asked, setAsked] = useState(false)
  const { ask } = usePanel()
  const chatId = useApp((s) => s.open?.chat.id)
  const busy = useApp((s) => !!chatId && s.busy.includes(chatId))
  const model = useApp(chosenModel)
  const line = lines.split('\n')[trouble.line - 1]?.trim().slice(0, 300) ?? ''
  const repair = async () => {
    if (!model) return
    setAsked(true)
    if (!(await ask(t.repairAsk(title, trouble.words, line), model))) setAsked(false)
  }
  return (
    <div className="panel-note" role="status">
      <span>{t.trouble}<small>{trouble.words}</small></span>
      {repairs && <Button disabled={busy || asked || !model} onClick={() => void repair()}>{t.repair}</Button>}
    </div>
  )
}

/** One page, running where it can reach nothing. The seal itself is in core/src/preview.rs. */
function Running({ page, item, title, repairs, pointing: { frame, point, ready } }: { page: Page; item: Item; title: string; repairs: boolean; pointing: Pointing }) {
  const { kept, keeps, trouble, blocked, startOver } = useCreation(item.id, frame, point)
  const [address, setAddress] = useState<string | null>(null)
  useEffect(() => {
    if (!kept) return
    let current = true
    void attempt(shell<string>('preview', { page: withKept(page, kept) })).then((a) => current && setAddress(a))
    return () => {
      current = false
      setAddress(null)
    }
  }, [kept])
  // a script that counts its own lines says nothing about the lines of a whole page
  const lines = trouble?.own && page.lines === page.html ? '' : page.lines
  return (
    <>
      {trouble && <Repair title={title} trouble={trouble} lines={lines} repairs={repairs} />}
      <div className="page">
        {address && <iframe key={address} ref={frame} onLoad={ready} title={title} src={address} sandbox="allow-scripts allow-forms" referrerPolicy="no-referrer" allow="" />}
      </div>
      <p className="page-note">
        <span>{t.sealed}{blocked && <> {t.wantsInternet}</>}{keeps && <> {t.keeps}</>}</span>
        {keeps && <button type="button" className="quiet" onClick={startOver}>{t.startOver}</button>}
      </p>
    </>
  )
}

/** Something that runs or is drawn. `repairs` when a model can be asked to mend it here. */
export function PageView({ items, item, version, title, repairs, pointing }: { items: Item[]; item: Item; version: number; title: string; repairs: boolean; pointing: Pointing }) {
  const { live } = item.versions[version]!
  const page = useMemo(() => (live ? null : wholePage(items, item, version)), [items, item, version, live])
  if (!page) return <div className="panel-wait"><Nano mood="run" size={78} place="local" /><p>{t.pageSoon}</p></div>
  if (!canSeal) return <div className="panel-wait"><Nano mood="error" size={78} place="local" /><p>{text.phone.cannotSeal}</p></div>
  // the items are new ones each time the chat changes, and that alone must not open the page again
  return <Running key={page.marks + page.html} page={page} item={item} title={title} repairs={repairs} pointing={pointing} />
}
