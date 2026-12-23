// The browser of a phone can't be started without video calls, as the window on the PC is. A page has
// none itself, see no_calls.js, but each frame it makes inside itself would come with new ones. So a page
// on a phone can't make frames: not from words, which all pass the only policy its rules allow, and not
// piece by piece. screens/phone-seal.spec.ts tries to get around it.
{
  // a browser that knows no such policies stops reading here
  if (!window.trustedTypes) window.stop()
  const FRAMES = /^(.*:)?(i?frame|frameset|object|embed|fencedframe|portal)$/i
  const MARKS = /<(?=(i?frame|object|embed|fencedframe|portal))/gi
  const NEW_MARKS = /<!entity/gi
  const PLACE = /location|href/i
  const INSIDE = /srcdoc/i
  const { apply } = Reflect
  const { defineProperty, getOwnPropertyNames } = Object
  const { test } = RegExp.prototype
  const { replace } = String.prototype
  const fits = (kind, words) => apply(test, kind, [words])
  const change = (words, from, to) => apply(replace, words, [from, to])
  const other = (name) => (fits(FRAMES, name) ? 'x-frame' : name)

  trustedTypes.createPolicy('default', {
    createHTML: (words, _, sink) => (fits(INSIDE, sink) ? '' : change(change(words, MARKS, '<x-'), NEW_MARKS, '<!--')),
    // code may run, but not in place of the page
    createScript: (code, _, sink) => (fits(PLACE, sink) ? null : code),
    createScriptURL: (address) => address,
  })

  const put = (on, name, value) => defineProperty(on, name, { value, writable: false, configurable: false })
  const page = Document.prototype
  const { createElement, createElementNS } = page
  const { createDocument } = DOMImplementation.prototype
  const { define } = CustomElementRegistry.prototype
  put(page, 'createElement', function (name, how) { return apply(createElement, this, [other(`${name}`), how]) })
  put(page, 'createElementNS', function (space, name, how) { return apply(createElementNS, this, [space, other(`${name}`), how]) })
  put(DOMImplementation.prototype, 'createDocument', function (space, name, kind = null) { return apply(createDocument, this, [space, name && other(`${name}`), kind]) })
  put(CustomElementRegistry.prototype, 'define', function (name, kind) { return apply(define, this, [name, kind]) })
  // what this writes may come in pieces, which can't be read before they are put together
  const write = function (...words) { (document.body ?? document.documentElement).insertAdjacentHTML('beforeend', words.join('')) }
  put(page, 'write', write)
  put(page, 'writeln', write)
  put(page, 'open', () => document)
  put(page, 'execCommand', () => false)
  for (const on of [page, Document, Element.prototype, ShadowRoot.prototype])
    for (const name of getOwnPropertyNames(on)) if (fits(/unsafe|stream/i, name)) delete on[name]
  delete window.XSLTProcessor
  // the checks above are made with these
  Object.freeze(RegExp.prototype)
}
