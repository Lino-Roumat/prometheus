import { useEffect, useMemo, useRef, useState } from 'react'
import { send } from '../chat/send'
import { shell } from '../host'
import { onPhone } from '../phone/on'
import { chosenModel } from '../chosen'
import { attempt, notify, useApp } from '../store'
import { text } from '../text'
import { Nano } from '../ui/Nano'
import { Button } from '../ui/parts'
import { useCreation, type Trouble } from './creation'
import type { Item } from './items'
import { wholePage, withKept, type Page } from './page'

const t = text.panel

/** On a phone the seal needs something that only some browsers have, see phone/src/seal.rs. */
const canSeal = !onPhone || 'trustedTypes' in window

/** Something in it went wrong, with a way to have the model repair it. */
function Repair({ title, trouble, lines, latest }: { title: string; trouble: Trouble; lines: string; latest: boolean }) {
  const [asked, setAsked] = useState(false)
  const chatId = useApp((s) => s.open?.chat.id)
  const busy = useApp((s) => !!chatId && s.busy.includes(chatId))
  const model = useApp(chosenModel)
  const line = lines.split('\n')[trouble.line - 1]?.trim().slice(0, 300) ?? ''
  const repair = async () => {
    if (!model || !chatId) return
    setAsked(true)
    try {
      await send({ chatId, model, text: t.repairAsk(title, trouble.words, line) })
    } catch (e) {
      notify(e)
      setAsked(false)
    }
  }
  return (
    <div className="panel-note" role="status">
      <span>{t.trouble}<small>{trouble.words}</small></span>
      {latest && <Button disabled={busy || asked || !model} onClick={() => void repair()}>{t.repair}</Button>}
    </div>
  )
}

/** One page, running where it can reach nothing. The seal itself is in core/src/preview.rs. */
function Running({ page, item, title, latest }: { page: Page; item: Item; title: string; latest: boolean }) {
  const frame = useRef<HTMLIFrameElement>(null)
  const { kept, keeps, trouble, blocked, startOver } = useCreation(item.id, frame)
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
      {trouble && <Repair title={title} trouble={trouble} lines={lines} latest={latest} />}
      <div className="page">
        {address && <iframe key={address} ref={frame} title={title} src={address} sandbox="allow-scripts allow-forms" referrerPolicy="no-referrer" allow="" />}
      </div>
      <p className="page-note">
        <span>{t.sealed}{blocked && <> {t.wantsInternet}</>}{keeps && <> {t.keeps}</>}</span>
        {keeps && <button type="button" className="quiet" onClick={startOver}>{t.startOver}</button>}
      </p>
    </>
  )
}

/** Something a model made that runs or is drawn. */
export function PageView({ items, item, version, title }: { items: Item[]; item: Item; version: number; title: string }) {
  const { live } = item.versions[version]!
  const page = useMemo(() => (live ? null : wholePage(items, item, version)), [items, item, version, live])
  if (!page) return <div className="panel-wait"><Nano mood="run" size={78} place="local" /><p>{t.pageSoon}</p></div>
  if (!canSeal) return <div className="panel-wait"><Nano mood="error" size={78} place="local" /><p>{text.phone.cannotSeal}</p></div>
  // the items are new ones each time the chat changes, and that alone must not open the page again
  return <Running key={page.marks + page.html} page={page} item={item} title={title} latest={version === item.versions.length - 1} />
}
