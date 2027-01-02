import { useEffect } from 'react'
import { QueuedJob, WrittenJobs } from './api'
import { Game } from './units'
import JobList from './JobList'

type Props = {
  game: Game
  jobs: QueuedJob[]
  gameTime: number
  icons: Record<string, string>
  onRemove: (index: number) => void
  profile: string
  name: string
  onName: (name: string) => void
  busy: boolean
  /** The plan is still being brought up to date with the save. */
  loading: boolean
  error: string
  written: WrittenJobs | null
  onWrite: () => void
  /** Offered when the plan could not be compared with the save. */
  onRetry?: () => void
  onClose: () => void
}

const jobCount = (n: number) => (n === 1 ? 'zakázku' : n < 5 ? `${n} zakázky` : `${n} zakázek`)

export default function FreightWriteDialog({ game, jobs, gameTime, icons, onRemove, profile, name, onName, busy, loading, error, written, onWrite, onRetry, onClose }: Props) {
  useEffect(() => {
    const close = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', close)
    return () => window.removeEventListener('keydown', close)
  }, [onClose])

  return (
    <div className="overlay" onClick={onClose}>
      <div className="dialog" role="dialog" aria-modal="true" aria-label="Zapsat do savu" onClick={(e) => e.stopPropagation()}>
        <h2>Zapsat do savu</h2>
        <JobList game={game} jobs={jobs} gameTime={gameTime} icons={icons} written={written ?? undefined} onRemove={written || busy ? undefined : onRemove} />
        <p className="muted small">Profil: {profile}</p>
        <label>
          Název savu
          <input value={name} disabled={busy || !!written} onChange={(e) => onName(e.target.value)} />
        </label>
        <p className="muted small">
          Hra musí být zavřená. Původní save zůstane beze změny, vše se zapíše do jednoho nového očíslovaného savu.
        </p>
        {error && (
          <p className="error">
            {error}
            {onRetry && !written && (
              <button className="link" onClick={onRetry}>
                Zkusit znovu
              </button>
            )}
          </p>
        )}
        {written ? (
          <>
            <p className="ok">
              Zapsáno do save/{written.folder}. Ve hře ho vyber v „Načíst hru“ („Pokračovat“ načte autosave). Zakázky najdeš na trhu nákladů u výchozích firem.
            </p>
            <div className="actions">
              <button onClick={onClose}>Zavřít</button>
            </div>
          </>
        ) : (
          <div className="actions">
            <button disabled={busy || loading || !jobs.length || !name} onClick={onWrite}>
              {busy ? 'Zapisuji…' : `Zapsat ${jobCount(jobs.length)}`}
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
