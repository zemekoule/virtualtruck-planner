import { useState } from 'react'
import App from './App'
import Freight from './Freight'

type Game = 'eut2' | 'ats'

function loadGame(): Game {
  try {
    return localStorage.getItem('game') === 'ats' ? 'ats' : 'eut2'
  } catch {
    return 'eut2'
  }
}

export default function Games() {
  const [game, setGame] = useState<Game>(loadGame)
  // Both stay mounted once opened, so that switching does not lose what the player has planned.
  const [visited, setVisited] = useState<Game[]>([game])

  const choose = (next: Game) => {
    setGame(next)
    setVisited((v) => (v.includes(next) ? v : [...v, next]))
    try {
      localStorage.setItem('game', next)
    } catch {
      // The last game is a convenience only.
    }
  }

  const gameSwitch = (
    <div className="segmented">
      <button className={game === 'eut2' ? 'on' : ''} title="Euro Truck Simulator 2" onClick={() => choose('eut2')}>
        ETS2 autobusy
      </button>
      <button className={game === 'ats' ? 'on' : ''} title="American Truck Simulator" onClick={() => choose('ats')}>
        ATS kamiony
      </button>
    </div>
  )

  return (
    <>
      {visited.includes('eut2') && <App hidden={game !== 'eut2'} gameSwitch={gameSwitch} />}
      {visited.includes('ats') && <Freight hidden={game !== 'ats'} gameSwitch={gameSwitch} />}
    </>
  )
}
