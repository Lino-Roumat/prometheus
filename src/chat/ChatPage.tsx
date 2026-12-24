import { Fragment, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { AwayChat } from '../archive/AwayBar'
import { useApp } from '../store'
import { text } from '../text'
import { Branched } from '../threads/Started'
import { IconButton } from '../ui/parts'
import { talk } from './talk'
import { Composer } from './Composer'
import { Answer, Question } from './Messages'

/** Follows the answer as it grows, until the person scrolls away to read. */
function useFollow(key: string, count: number) {
  const box = useRef<HTMLDivElement>(null)
  const inside = useRef<HTMLDivElement>(null)
  const follow = useRef(true)
  const [away, setAway] = useState(false)
  const toEnd = () => {
    follow.current = true
    box.current!.scrollTop = box.current!.scrollHeight
  }
  useLayoutEffect(toEnd, [key, count])
  useLayoutEffect(() => {
    const b = box.current!
    const grown = new ResizeObserver(() => follow.current && toEnd())
    grown.observe(inside.current!)
    grown.observe(b)
    let before = b.scrollTop
    const scrolled = () => {
      const left = b.scrollHeight - b.scrollTop - b.clientHeight
      // only going up counts as leaving: a growing answer also makes distance
      if (b.scrollTop < before - 2 && left > 40) follow.current = false
      else if (left < 40) follow.current = true
      before = b.scrollTop
      setAway(left > 300)
    }
    b.addEventListener('scroll', scrolled, { passive: true })
    return () => {
      grown.disconnect()
      b.removeEventListener('scroll', scrolled)
    }
  }, [])
  const toMessage = (id: string) => {
    const b = box.current!
    // off while it moves, or a growing answer would pull it back
    follow.current = false
    b.querySelector(`[data-message="${id}"]`)?.scrollIntoView({ block: 'start' })
    follow.current = b.scrollHeight - b.scrollTop - b.clientHeight < 40
  }
  return { box, inside, away, toEnd, toMessage }
}

export function ChatPage() {
  const open = useApp((s) => s.open)!
  const id = open.chat.id
  const busy = useApp((s) => s.busy.includes(id))
  const { box, inside, away, toEnd, toMessage } = useFollow(id, open.messages.length)
  useEffect(() => {
    talk.set(id, toMessage)
    return () => void talk.delete(id)
  })
  return (
    <>
      <AwayChat chat={open.chat} />
      <div className="messages" ref={box} tabIndex={-1}>
        <div className="column" ref={inside}>
          {open.messages.map((m, n) => (
            <Fragment key={m.id}>
              {m.role === 'user'
                ? <Question m={m} busy={busy} />
                : <Answer m={m} busy={busy} last={n === open.messages.length - 1} running={open.running?.messageId === m.id ? open.running : null} />}
              {m.copied && !open.messages[n + 1]?.copied && <Branched from={open.chat.branchOf} />}
            </Fragment>
          ))}
        </div>
      </div>
      <div className="dock">
        {away && <IconButton className="to-end" icon="down" label={text.chat.latest} onClick={toEnd} />}
        <Composer key={id} chatId={id} placeholder={text.box.placeholder} />
      </div>
    </>
  )
}
