import { useEffect, useRef } from 'react'
import { Load } from './api'
import TrailerPicture from './TrailerPicture'

/** Can be opened over the write dialog: a modal keeps the focus away from it. */
export default function TrailerDialog({ load, name, onClose }: { load: Load; name: string; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)

  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal()
    // The browser closes this one by itself, the write dialog must not see the key.
    const keep = (e: KeyboardEvent) => e.key === 'Escape' && e.stopPropagation()
    window.addEventListener('keydown', keep, true)
    return () => window.removeEventListener('keydown', keep, true)
  }, [])

  const close = () => dialog.current?.close()

  return (
    <dialog
      className="modal"
      ref={dialog}
      aria-label="Návěs"
      onClose={onClose}
      onClick={(e) => {
        e.stopPropagation()
        if (e.target === e.currentTarget) close()
      }}
    >
      <div className="dialog">
        <h2>{name}</h2>
        <TrailerPicture load={load} />
        <div className="actions">
          <button onClick={close}>Zavřít</button>
        </div>
      </div>
    </dialog>
  )
}
