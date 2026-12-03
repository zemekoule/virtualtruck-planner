import { useEffect } from 'react'
import { QueuedItem } from './api'
import { clock, nextDeparture, weekday } from './format'

type Props = {
  items: QueuedItem[]
  gameTime: number
  onRemove: (index: number) => void
  name: string
  onName: (name: string) => void
  busy: boolean
  written: string
  onWrite: () => void
  onClose: () => void
}

export default function WriteDialog({ items, gameTime, onRemove, name, onName, busy, written, onWrite, onClose }: Props) {
  useEffect(() => {
    const close = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', close)
    return () => window.removeEventListener('keydown', close)
  }, [onClose])

  return (
    <div className="overlay" onClick={onClose}>
      <div className="dialog" onClick={(e) => e.stopPropagation()}>
        <h2>Zapsat do savu</h2>
        <ul className="stops">
          {items.map((item, i) => (
            <li key={i}>
              <span className="dot" />
              {item.label}
              <span className="muted small">
                odjezd {weekday(nextDeparture(gameTime, item.departure))} {clock(item.departure)}
              </span>
              {!written && (
                <button className="link remove" title="Odebrat ze zápisu" onClick={() => onRemove(i)}>
                  ✕
                </button>
              )}
            </li>
          ))}
        </ul>
        <label>
          Název savu
          <input value={name} onChange={(e) => onName(e.target.value)} />
        </label>
        <p className="muted small">
          Hra musí být zavřená. Původní save zůstane beze změny, trasy se zapíšou do nového očíslovaného savu, každá místo jiné nabídky.
        </p>
        {written ? (
          <>
            <p className="ok">Zapsáno do save/{written}. Ve hře ho vyber v „Načíst hru“ („Pokračovat“ načte autosave).</p>
            <div className="actions">
              <button onClick={onClose}>Zavřít</button>
            </div>
          </>
        ) : (
          <div className="actions">
            <button disabled={busy || !items.length || !name} onClick={onWrite}>
              {busy ? 'Zapisuji…' : items.length > 1 ? `Zapsat ${items.length} trasy` : 'Zapsat trasu'}
            </button>
            <button className="secondary" onClick={onClose}>
              Zavřít
            </button>
          </div>
        )}
      </div>
    </div>
  )
}
