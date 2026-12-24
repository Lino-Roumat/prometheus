import * as React from 'react'
import * as jsx from 'react/jsx-runtime'
import * as Dom from 'react-dom'
import { createRoot, hydrateRoot } from 'react-dom/client'

const roots = new WeakMap()
/** Models still write this older way, which React itself no longer has. */
function render(what, where) {
  if (!roots.has(where)) roots.set(where, createRoot(where))
  roots.get(where).render(what)
}
const ReactDOM = { ...Dom, createRoot, hydrateRoot, render }
Object.assign(window, { React, ReactDOM })
Object.assign(__prometheus.libraries, { react: React, 'react-dom': ReactDOM, 'react/jsx-runtime': jsx })
