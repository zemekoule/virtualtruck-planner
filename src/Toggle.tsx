import { ReactNode } from 'react'

export default function Toggle({ on, onChange, children }: { on: boolean; onChange: (on: boolean) => void; children: ReactNode }) {
  return (
    <button type="button" className="toggle" role="checkbox" aria-checked={on} onClick={() => onChange(!on)}>
      <span className="toggle-box">{on && '✓'}</span>
      <span>{children}</span>
    </button>
  )
}
