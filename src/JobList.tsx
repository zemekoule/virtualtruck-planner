import { useRef, useState } from 'react'
import { QueuedJob, WrittenJobs } from './api'
import { EditIcon } from './icons'
import TrailerDialog from './TrailerDialog'
import { clock, companyName, dayCount, duration, jobDays, URGENCY, weekday } from './format'
import { Game, UNITS } from './units'

type Props = {
  game: Game
  jobs: QueuedJob[]
  gameTime: number
  /** Pictures of cargo by its id, empty without the game. */
  icons: Record<string, string>
  written?: WrittenJobs
  editing?: number | null
  onEdit?: (index: number) => void
  onRemove?: (index: number) => void
}

/** Planned jobs in the order they are to be driven. */
export default function JobList({ game, jobs, gameTime, icons, written, editing, onEdit, onRemove }: Props) {
  const { distance, unit } = UNITS[game]
  const [trailer, setTrailer] = useState<QueuedJob | null>(null)
  const opener = useRef<HTMLButtonElement | null>(null)

  // Safari does not focus a clicked button, so the browser alone would not return the focus to it.
  const closeTrailer = () => {
    setTrailer(null)
    opener.current?.focus()
  }

  return (
    <>
      <ul className="stops">
        {jobs.map((q, i) => {
          const done = written?.jobs[i]
          const until = done?.expires ?? gameTime + jobDays(jobs.slice(0, i)) * 1440
          return (
            <li key={i} className={i === editing ? 'editing' : undefined}>
              <span className="step">{i + 1}</span>
              <div className="item">
                {q.from.city} → {q.to.city}
                <div className="muted small">
                  {companyName(q.from)} → {companyName(q.to)}
                </div>
                <div className="muted small">
                  {q.cargo}
                  {q.namesake && !icons[q.job.cargo] && ` (${q.job.cargo})`} · {done ? distance(done.km) : `${q.estimated ? 'asi ' : ''}${distance(q.shownKm)}`} {unit}
                  {q.ferryTime > 0 && ` · trajekt ${duration(q.ferryTime)}`}
                </div>
                <div className="small">
                  <button
                    className="link"
                    title="Ukázat návěs"
                    onClick={(e) => {
                      opener.current = e.currentTarget
                      setTrailer(q)
                    }}
                  >
                    {q.trailer}
                  </button>
                </div>
                <div className="muted small">
                  Převzít do {weekday(until)} {clock(until % 1440)}, platí {dayCount(Math.round((until - gameTime) / 1440))}
                  {q.job.urgency > 0 && ` · ${URGENCY[q.job.urgency].toLowerCase()}`}
                </div>
              </div>
              {icons[q.job.cargo] && <img className="cargo" src={icons[q.job.cargo]} alt="" />}
              {onEdit && (
                <button className="link" title="Upravit zakázku" disabled={i === editing} onClick={() => onEdit(i)}>
                  <EditIcon />
                </button>
              )}
              {onRemove && (
                <button className="link remove" title="Odebrat zakázku" onClick={() => onRemove(i)}>
                  ✕
                </button>
              )}
            </li>
          )
        })}
      </ul>
      {trailer && <TrailerDialog load={trailer.load} name={trailer.trailer} onClose={closeTrailer} />}
    </>
  )
}
