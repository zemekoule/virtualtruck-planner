import { useEffect } from 'react'
import { Place, WrittenJob } from './api'
import { companyName, miles } from './format'

type Props = {
  from: Place
  to: Place
  cargo: string
  profile: string
  name: string
  onName: (name: string) => void
  busy: boolean
  error: string
  written: WrittenJob | null
  onWrite: () => void
  onClose: () => void
}

export default function FreightWriteDialog({ from, to, cargo, profile, name, onName, busy, error, written, onWrite, onClose }: Props) {
  useEffect(() => {
    const close = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', close)
    return () => window.removeEventListener('keydown', close)
  }, [onClose])

  return (
    <div className="overlay" onClick={onClose}>
      <div className="dialog" role="dialog" aria-modal="true" aria-label="Zapsat do savu" onClick={(e) => e.stopPropagation()}>
        <h2>Zapsat do savu</h2>
        <ul className="stops">
          <li>
            <span className="dot" />
            {from.city} <span className="muted small">{companyName(from)}</span>
          </li>
          <li>
            <span className="dot" />
            {to.city} <span className="muted small">{companyName(to)}</span>
          </li>
        </ul>
        <p>{cargo}</p>
        <p className="muted small">Profil: {profile}</p>
        <label>
          Název savu
          <input value={name} disabled={busy || !!written} onChange={(e) => onName(e.target.value)} />
        </label>
        <p className="muted small">
          Hra musí být zavřená. Původní save zůstane beze změny, zakázka se zapíše do nového očíslovaného savu.
        </p>
        {error && <p className="error">{error}</p>}
        {written ? (
          <>
            <p className="ok">
              Zapsáno do save/{written.folder}, vzdálenost {miles(written.km)} mil. Ve hře ho vyber v „Načíst hru“ („Pokračovat“ načte autosave). Zakázku najdeš na trhu nákladů u firmy {companyName(from)} ve
              městě {from.city}.
            </p>
            <div className="actions">
              <button onClick={onClose}>Zavřít</button>
            </div>
          </>
        ) : (
          <div className="actions">
            <button disabled={busy || !name} onClick={onWrite}>
              {busy ? 'Zapisuji…' : 'Zapsat zakázku'}
            </button>
            <button className="secondary" disabled={busy} onClick={onClose}>
              Zavřít
            </button>
          </div>
        )}
      </div>
    </div>
  )
}
