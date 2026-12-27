import { useEffect } from 'react'
import { Load } from './api'
import TrailerPicture from './TrailerPicture'

/** Can be opened over the write dialog, so closing it must not reach that one. */
export default function TrailerDialog({ load, name, onClose }: { load: Load; name: string; onClose: () => void }) {
  useEffect(() => {
    const close = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return
      e.stopPropagation()
      onClose()
    }
    window.addEventListener('keydown', close, true)
    return () => window.removeEventListener('keydown', close, true)
  }, [onClose])

  return (
    <div
      className="overlay"
      onClick={(e) => {
        e.stopPropagation()
        onClose()
      }}
    >
      <div className="dialog" role="dialog" aria-modal="true" aria-label="Návěs" onClick={(e) => e.stopPropagation()}>
        <h2>{name}</h2>
        <TrailerPicture load={load} />
        <div className="actions">
          <button autoFocus onClick={onClose}>
            Zavřít
          </button>
        </div>
      </div>
    </div>
  )
}
