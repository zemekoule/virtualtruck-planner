const Icon = ({ title, path, className }: { title: string; path: string; className?: string }) => (
  <svg className={className ? `icon ${className}` : 'icon'} viewBox="0 0 16 16" role="img" aria-label={title}>
    <title>{title}</title>
    <path d={path} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
)

export const EditIcon = () => <Icon title="Upravit zakázku" path="M10.8 2.8l2.4 2.4L5.6 12.8l-3 .6.6-3zM9.2 4.4l2.4 2.4" />
export const LoadedIcon = () => <Icon className="done" title="Odtud už jsi vezl" path="M8 10V2.5M4.8 5.5L8 2.3l3.2 3.2M2.5 10v3.5h11V10" />
export const UnloadedIcon = () => <Icon className="done" title="Sem už jsi doručil" path="M8 2.3v7.5M4.8 6.6L8 9.8l3.2-3.2M2.5 10v3.5h11V10" />
export const CarriedIcon = () => <Icon className="done" title="Tenhle náklad už jsi vezl" path="M3 8.4l3.3 3.3L13 4.8" />
