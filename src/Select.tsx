import { ReactNode, useEffect, useMemo, useRef, useState } from 'react'

/** An empty `picture` keeps its place in a list where the others have one. */
export type Option = { value: string; label: string; hint?: string; icons?: ReactNode; picture?: string }

const Picture = ({ src }: { src: string }) => (src ? <img className="picture" src={src} alt="" /> : <span className="picture" />)

const fold = (text: string) =>
  text
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLowerCase()

// Lists this long get a search field.
const SEARCH_FROM = 8

export default function Select({
  value,
  options,
  onChange,
  onClear,
  placeholder = 'Vyber…',
}: {
  value: string
  options: Option[]
  onChange: (value: string) => void
  onClear?: () => void
  placeholder?: string
}) {
  const [open, setOpen] = useState(false)
  const [query, setQuery] = useState('')
  const [active, setActive] = useState(0)
  const root = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const searchable = options.length >= SEARCH_FROM

  const shown = useMemo(() => {
    const words = fold(query).split(/\s+/).filter(Boolean)
    return options.filter((o) => {
      const text = fold(`${o.label} ${o.hint ?? ''}`)
      return words.every((w) => text.includes(w))
    })
  }, [options, query])

  useEffect(() => {
    if (!open) return
    const close = (e: MouseEvent) => root.current && !root.current.contains(e.target as Node) && setOpen(false)
    document.addEventListener('mousedown', close)
    return () => document.removeEventListener('mousedown', close)
  }, [open])

  useEffect(() => {
    list.current?.children[active]?.scrollIntoView({ block: 'nearest' })
  }, [active, open])

  const toggle = () => {
    if (!open) {
      setQuery('')
      setActive(Math.max(0, options.findIndex((o) => o.value === value)))
    }
    setOpen(!open)
  }

  const pick = (option: Option | undefined) => {
    if (!option) return
    onChange(option.value)
    setOpen(false)
  }

  const onKey = (e: React.KeyboardEvent) => {
    if (!open) {
      if (['ArrowDown', 'Enter', ' '].includes(e.key)) {
        e.preventDefault()
        toggle()
      }
      return
    }
    if (e.key === 'ArrowDown') setActive(Math.min(active + 1, shown.length - 1))
    else if (e.key === 'ArrowUp') setActive(Math.max(active - 1, 0))
    else if (e.key === 'Enter') pick(shown[active])
    else if (e.key === 'Escape') setOpen(false)
    else return
    e.preventDefault()
    e.stopPropagation()
  }

  const selected = options.find((o) => o.value === value)

  return (
    <div className={open ? 'select open' : 'select'} ref={root} onKeyDown={onKey}>
      <button type="button" className="select-button" onClick={toggle}>
        {selected ? (
          <span>
            {selected.picture && <Picture src={selected.picture} />}
            {selected.label} {selected.icons} {selected.hint && <span className="muted">{selected.hint}</span>}
          </span>
        ) : (
          <span className="muted">{placeholder}</span>
        )}
        <span className="chevron">▾</span>
      </button>
      {onClear && value && (
        <button type="button" className="select-clear" title="Zrušit výběr" onClick={onClear} onKeyDown={(e) => e.stopPropagation()}>
          ✕
        </button>
      )}
      {open && (
        // In a <label>, a click inside would otherwise be forwarded to the button and reopen the list.
        <div className="select-pop" onClick={(e) => e.preventDefault()}>
          {searchable && (
            <input
              autoFocus
              className="select-search"
              placeholder="Hledat…"
              value={query}
              onChange={(e) => {
                setQuery(e.target.value)
                setActive(0)
              }}
            />
          )}
          <ul ref={list} role="listbox">
            {shown.map((o, i) => (
              <li
                key={o.value}
                role="option"
                aria-selected={o.value === value}
                className={[i === active && 'active', o.value === value && 'selected'].filter(Boolean).join(' ')}
                onMouseEnter={() => setActive(i)}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => pick(o)}
              >
                {o.picture !== undefined && <Picture src={o.picture} />}
                <span>
                  {o.label} {o.icons} {o.hint && <span className="muted small">{o.hint}</span>}
                </span>
              </li>
            ))}
            {shown.length === 0 && <li className="muted small none">Nic nenalezeno</li>}
          </ul>
        </div>
      )}
    </div>
  )
}
