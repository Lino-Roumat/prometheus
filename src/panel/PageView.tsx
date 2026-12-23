import { useEffect, useMemo, useState } from 'react'
import { shell } from '../host'
import { onPhone } from '../phone/on'
import { attempt } from '../store'
import { text } from '../text'
import { Nano } from '../ui/Nano'
import type { Item } from './items'
import { wantsInternet, wholePage } from './page'

const t = text.panel

/** On a phone the seal needs something that only some browsers have, see phone/src/seal.rs. */
const canSeal = !onPhone || 'trustedTypes' in window

/** Runs a web page where it can reach nothing. The seal itself is in core/src/preview.rs. */
export function PageView({ items, item, version, title }: { items: Item[]; item: Item; version: number; title: string }) {
  const live = item.versions[version]!.live
  const page = useMemo(() => (live ? null : wholePage(items, item, version)), [items, item, version, live])
  const [address, setAddress] = useState<string | null>(null)
  useEffect(() => {
    if (page === null || !canSeal) return
    let current = true
    void attempt(shell<string>('preview', { page })).then((a) => current && setAddress(a))
    return () => {
      current = false
      setAddress(null)
    }
  }, [page])
  if (page === null) return <div className="panel-wait"><Nano mood="run" size={78} place="local" /><p>{t.pageSoon}</p></div>
  if (!canSeal) return <div className="panel-wait"><Nano mood="error" size={78} place="local" /><p>{text.phone.cannotSeal}</p></div>
  return (
    <>
      <div className="page">
        {address && <iframe key={address} title={title} src={address} sandbox="allow-scripts allow-forms" referrerPolicy="no-referrer" allow="" />}
      </div>
      <p className="page-note">{t.sealed}{wantsInternet(page) && <> {t.wantsInternet}</>}</p>
    </>
  )
}
