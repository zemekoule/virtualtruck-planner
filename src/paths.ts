/** The ETS2 folder is shared by buses and trucks, the line database is only for buses. */
export type Paths = { ets2Dir: string; db: string }

export function loadPaths(): Paths | null {
  try {
    return JSON.parse(localStorage.getItem('paths') ?? 'null')
  } catch {
    return null
  }
}

export function savePaths(paths: Paths) {
  try {
    localStorage.setItem('paths', JSON.stringify(paths))
  } catch {
    // Paths are a convenience only.
  }
}
