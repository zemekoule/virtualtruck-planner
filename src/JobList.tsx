import { QueuedJob, WrittenJobs } from './api'
import { EditIcon } from './icons'
import { clock, companyName, dayCount, jobDays, miles, URGENCY, weekday } from './format'

type Props = {
  jobs: QueuedJob[]
  gameTime: number
  written?: WrittenJobs
  editing?: number | null
  onEdit?: (index: number) => void
  onRemove?: (index: number) => void
}

/** Planned jobs in the order they are to be driven. */
export default function JobList({ jobs, gameTime, written, editing, onEdit, onRemove }: Props) {
  return (
    <ul className="stops">
      {jobs.map((q, i) => {
        const done = written?.jobs[i]
        const until = done?.expires ?? gameTime + jobDays(jobs.slice(0, i).map((j) => j.shownKm)) * 1440
        return (
          <li key={i} className={i === editing ? 'editing' : undefined}>
            <span className="step">{i + 1}</span>
            <div className="item">
              {q.from.city} → {q.to.city}
              <div className="muted small">
                {companyName(q.from)} → {companyName(q.to)}
              </div>
              <div className="muted small">
                {q.cargo} · {done ? miles(done.km) : `${q.estimated ? 'asi ' : ''}${miles(q.shownKm)}`} mil · {q.trailer}
              </div>
              <div className="muted small">
                Převzít do {weekday(until)} {clock(until % 1440)}, platí {dayCount(Math.round((until - gameTime) / 1440))}
                {q.job.urgency > 0 && ` · ${URGENCY[q.job.urgency].toLowerCase()}`}
              </div>
            </div>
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
  )
}
