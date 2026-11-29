import { ReactNode, useEffect } from 'react'

type Props = {
  summary: string
  departure: ReactNode
  name: string
  onName: (name: string) => void
  label: string
  canWrite: boolean
  busy: boolean
  written: string
  onWrite: () => void
  onClose: () => void
}

export default function WriteDialog({ summary, departure, name, onName, label, canWrite, busy, written, onWrite, onClose }: Props) {
  useEffect(() => {
    const close = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', close)
    return () => window.removeEventListener('keydown', close)
  }, [onClose])

  return (
    <div className="overlay" onClick={onClose}>
      <div className="dialog" onClick={(e) => e.stopPropagation()}>
        <h2>Zapsat do savu</h2>
        <p className="muted small">{summary}</p>
        <label>
          Odjezd
          {departure}
        </label>
        <label>
          Název savu
          <input value={name} onChange={(e) => onName(e.target.value)} />
        </label>
        <p className="muted small">Hra musí být zavřená. Původní save zůstane beze změny, nabídka se zapíše do nového očíslovaného savu.</p>
        {written ? (
          <>
            <p className="ok">Zapsáno do save/{written}. Ve hře ho vyber v „Načíst hru“ („Pokračovat“ načte autosave).</p>
            <div className="actions">
              <button onClick={onClose}>Zavřít</button>
            </div>
          </>
        ) : (
          <div className="actions">
            <button disabled={busy || !canWrite} onClick={onWrite}>
              {busy ? 'Zapisuji…' : label}
            </button>
            <button className="secondary" onClick={onClose}>
              Zrušit
            </button>
          </div>
        )}
      </div>
    </div>
  )
}
