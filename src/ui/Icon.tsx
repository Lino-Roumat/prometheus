const PATHS = {
  plus: <path d="M12 5v14M5 12h14" />,
  projects: <><rect x="4" y="4" width="6.5" height="6.5" rx="1.5" /><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5" /><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5" /><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5" /></>,
  search: <><circle cx="11" cy="11" r="6.5" /><path d="M16 16l4.5 4.5" /></>,
  gear: <><path d="M4 7h9M19 7h1M4 17h1M11 17h9" /><circle cx="16" cy="7" r="2.5" /><circle cx="8" cy="17" r="2.5" /></>,
  down: <path d="M7 10l5 5 5-5" />,
  left: <path d="M14 7l-5 5 5 5" />,
  right: <path d="M10 7l5 5-5 5" />,
  back: <path d="M19 12H5M11 6l-6 6 6 6" />,
  up: <path d="M12 19V5M6 11l6-6 6 6" />,
  check: <path d="M5 12.5l4.5 4.5L19 7.5" />,
  copy: <><rect x="8.5" y="8.5" width="11" height="11" rx="2" /><path d="M15.5 5.5v-1h-11v11h1" /></>,
  branch: <><circle cx="7" cy="6" r="2" /><circle cx="7" cy="18" r="2" /><circle cx="17" cy="8" r="2" /><path d="M7 8v8M17 10c0 4-10 2-10 6" /></>,
  redo: <path d="M5 12a7 7 0 1 0 2.1-5L5 9M5 4.5V9h4.5" />,
  pen: <path d="M4.5 19.5l1-4L16 5l3 3L8.5 18.5z" />,
  bin: <path d="M4.5 7h15M9.500 7V4.500h5V7M6.500 7l1 12.500h9l1-12.500" />,
  file: <path d="M6 3.5h8l4.5 4.5v12.5h-12.5zM14 3.5v4.5h4.5" />,
  panel: <><rect x="3.5" y="4.5" width="17" height="15" rx="2" /><path d="M14 4.5v15" /><path d="M14 4.5h4.500a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H14z" fill="currentColor" stroke="none" opacity=".3" /></>,
  beside: <><rect x="3.5" y="4.5" width="17" height="15" rx="2" /><path d="M12 4.5v15" /></>,
  web: <><rect x="3.5" y="4.5" width="17" height="15" rx="2" /><path d="M3.5 9h17" /></>,
  image: <><rect x="3.5" y="4.5" width="17" height="15" rx="2" /><path d="M4 16.500l4.500-4.500 3.500 3.500 3-3 5 5" /></>,
  globe: <><circle cx="12" cy="12" r="8.5" /><path d="M3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17" /></>,
  code: <path d="M9 7l-5 5 5 5M15 7l5 5-5 5" />,
  save: <path d="M12 4v11M7.5 10.5L12 15l4.5-4.5M4.5 19.5h15" />,
  minimize: <path d="M6 12h12" />,
  maximize: <rect x="6.5" y="6.5" width="11" height="11" />,
  close: <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />,
  more: <path d="M6 12h.01M12 12h.01M18 12h.01" strokeWidth="2.2" />,
  star: <path d="M12 4l2.5 5.200 5.700.8-4.100 4 1 5.700-5.100-2.700-5.100 2.700 1-5.700-4.100-4 5.700-.8z" />,
  play: <path d="M8 5.500v13l11-6.500z" />,
  stop: <rect x="7" y="7" width="10" height="10" rx="1.5" fill="currentColor" stroke="none" />,
  pull: <><circle cx="7" cy="6" r="2.3" /><circle cx="7" cy="18" r="2.3" /><circle cx="17" cy="18" r="2.3" /><path d="M7 8.3v7.4M17 15.7V9.5a3 3 0 0 0-3-3h-3M13.3 4l-2.5 2.5L13.3 9" /></>,
  speech: <path d="M5 5h14a1 1 0 0 1 1 1v9.5a1 1 0 0 1-1 1h-7l-4 3.5v-3.5H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z" />,
  menu: <path d="M4 7h16M4 12h16M4 17h16" />,
  camera: <><path d="M14.500 5h-5L7.500 7.500h-3a1.500 1.500 0 0 0-1.500 1.500v9a1.500 1.500 0 0 0 1.500 1.500h15a1.500 1.500 0 0 0 1.500-1.500v-9a1.500 1.500 0 0 0-1.500-1.500h-3z" /><circle cx="12" cy="13" r="3.200" /></>,
  pc: <><rect x="3.500" y="4.500" width="17" height="11.500" rx="2" /><path d="M8.500 20h7M12 16v4" /></>,
  phone: <><rect x="7" y="3.500" width="10" height="17" rx="2" /><path d="M11 17.500h2" /></>,
  diagram: <><rect x="8.500" y="3.500" width="7" height="5" rx="1.2" /><rect x="3.500" y="15.500" width="7" height="5" rx="1.2" /><rect x="13.500" y="15.500" width="7" height="5" rx="1.2" /><path d="M12 8.500v3.500M7 15.500V12h10v3.500" /></>,
  larger: <path d="M14 5h5v5M19 5l-6 6M10 19H5v-5M5 19l6-6" />,
  smaller: <path d="M19 10h-5V5M14 10l6-6M5 14h5v5M10 14l-6 6" />,
  creations: <><path d="M12 3.500l2.200 5.300 5.300 2.200-5.300 2.200L12 18.500l-2.200-5.300L4.500 11l5.300-2.200z" /><path d="M18.500 16v4.500M16.250 18.250h4.500" /></>,
  box: <path d="M4 5h16v4H4zM5.5 9v10h13V9M10 13h4" />,
  lock: <><rect x="5.5" y="10.500" width="13" height="9" rx="1.500" /><path d="M8.500 10.500V8a3.500 3.500 0 0 1 7 0v2.500" /></>,
  point: <><path d="M10.5 10.500l9.500 3.600-4.300 1.600-1.600 4.300z" /><path d="M4.500 8.500V7A2.500 2.500 0 0 1 7 4.500h1.500M12.500 4.500h1.500A2.500 2.500 0 0 1 16.500 7v1M4.500 12.500V14A2.500 2.500 0 0 0 7 16.500h1" /></>,
  pin: <path d="M9 4h6M10 4v6l-3 4h10l-3-4V4M12 14v6" />,
}

export type IconName = keyof typeof PATHS

export function Icon({ name, size = 18, filled }: { name: IconName; size?: number; filled?: boolean }) {
  return (
    <svg aria-hidden width={size} height={size} viewBox="0 0 24 24" fill={filled ? 'currentColor' : 'none'} stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      {PATHS[name]}
    </svg>
  )
}

/** Three bars that fill up with the reasoning effort. */
export function Bars({ level }: { level: 0 | 1 | 2 | 3 | 4 }) {
  // with Max all of them are at the top
  const bars = level > 3 ? ['M0 0h2v9h-2z', 'M3 0h2v9h-2z', 'M6 0h2v9h-2z'] : ['M0 6h2v3h-2z', 'M3 3h2v6h-2z', 'M6 0h2v9h-2z']
  return (
    <svg aria-hidden width="18" height="18" viewBox="0 0 9 9" shapeRendering="crispEdges" fill={level > 3 ? 'var(--local)' : 'currentColor'}>
      {bars.map((d, n) => <path key={d} d={d} opacity={n < level ? 1 : 0.25} />)}
    </svg>
  )
}
