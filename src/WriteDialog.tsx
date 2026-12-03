import { useEffect } from 'react'
import { QueuedItem } from './api'
import { cityName } from './cities'
import { clock, weekday } from './format'

type Props = {
  items: QueuedItem[]
  onRemove: (index: number) => void
  name: string
  onName: (name: string) => void
  busy: boolean
  written: string
  onWrite: () => void
  onClose: () => void
}

const stops = (item: QueuedItem) => (item.kind === 'line' ? item.cities : [item.city, item.viewpoint, item.city])

export default function WriteDialog({ items, onRemove, name, onName, busy, written, onWrite, onClose }: Props) {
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
              <div className="item">
                {item.label}
                <div className="muted small">{stops(item).map(cityName).join(' → ')}</div>
                <div className="muted small">
                  odjezd {weekday(item.departureAt)} {clock(item.departureAt)} · příjezd {weekday(item.arrivalAt)} {clock(item.arrivalAt)}
                </div>
              </div>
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
