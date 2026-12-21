/** Splits Markdown where a new top-level part surely begins, so finished parts are not drawn again
 *  while the last one is still being written. Joining the parts gives the text back. */
export function blocks(text: string): string[] {
  // links defined elsewhere in the text only work when it stays whole
  if (/^\s{0,3}\[[^\]]+\]:/m.test(text)) return [text]
  const out: string[] = []
  let part = ''
  let fence = ''
  let blank = false
  for (const line of text.split(/(?<=\n)/)) {
    const mark = /^\s*(`{3,}|~{3,}|\$\$)/.exec(line)?.[1]
    // indented lines, lists and tables can belong to what came before
    if (!fence && blank && /^[^\s\-*+\d|>]/.test(line)) {
      out.push(part)
      part = ''
    }
    if (mark && !fence) {
      if (!(mark === '$$' && line.trim().length > 2 && line.trim().endsWith('$$'))) fence = mark
    } else if (mark && fence && mark[0] === fence[0] && mark.length >= fence.length && line.trim() === mark) fence = ''
    blank = !line.trim()
    part += line
  }
  if (part) out.push(part)
  return out
}
