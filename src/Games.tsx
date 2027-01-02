import { useEffect, useState } from 'react'
import App from './App'
import Freight from './Freight'
import { loadPaths, Paths, savePaths } from './paths'

// 'eut2' and 'ats' are stored since there was one of each.
const MODES = [
  { id: 'eut2', label: 'ETS2 autobusy', title: 'Euro Truck Simulator 2' },
  { id: 'eut2-freight', label: 'ETS2 kamiony', title: 'Euro Truck Simulator 2' },
  { id: 'ats', label: 'ATS kamiony', title: 'American Truck Simulator' },
] as const
type Mode = (typeof MODES)[number]['id']

function loadMode(): Mode {
  try {
    const stored = localStorage.getItem('game')
    return MODES.find((m) => m.id === stored)?.id ?? 'eut2'
  } catch {
    return 'eut2'
  }
}

export default function Games() {
  const [mode, setMode] = useState<Mode>(loadMode)
  const [paths, setPaths] = useState<Paths | null>(loadPaths)
  // All stay mounted once opened, so that switching does not lose what the player has planned.
  const [visited, setVisited] = useState<Mode[]>([mode])

  useEffect(() => {
    if (paths) savePaths(paths)
  }, [paths])

  const choose = (next: Mode) => {
    setMode(next)
    setVisited((v) => (v.includes(next) ? v : [...v, next]))
    try {
      localStorage.setItem('game', next)
    } catch {
      // The last choice is a convenience only.
    }
  }

  const gameSwitch = (
    <div className="segmented">
      {MODES.map((m) => (
        <button key={m.id} className={mode === m.id ? 'on' : ''} title={m.title} onClick={() => choose(m.id)}>
          {m.label}
        </button>
      ))}
    </div>
  )

  return (
    <>
      {visited.includes('eut2') && <App hidden={mode !== 'eut2'} gameSwitch={gameSwitch} paths={paths} setPaths={setPaths} />}
      {visited.includes('eut2-freight') && (
        <Freight game="eut2" hidden={mode !== 'eut2-freight'} gameSwitch={gameSwitch} shared={{ paths, setPaths }} />
      )}
      {visited.includes('ats') && <Freight game="ats" hidden={mode !== 'ats'} gameSwitch={gameSwitch} />}
    </>
  )
}
