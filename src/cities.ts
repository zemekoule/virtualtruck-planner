import cityNames from './cities.json'
import cityCountries from './city_countries.json'

const names = cityNames as Record<string, string>
const countries = cityCountries as Record<string, string>

// Game country codes → ISO, the Czech names then come from Intl.
const ISO: Record<string, string> = {
  albania: 'AL', austria: 'AT', belgium: 'BE', bosnia: 'BA', bulgaria: 'BG', croatia: 'HR', czech: 'CZ', denmark: 'DK', estonia: 'EE',
  finland: 'FI', france: 'FR', germany: 'DE', greece: 'GR', hungary: 'HU', iceland: 'IS', italy: 'IT', kosovo: 'XK', latvia: 'LV',
  lithuania: 'LT', luxembourg: 'LU', macedonia: 'MK', montenegro: 'ME', netherlands: 'NL', norway: 'NO', poland: 'PL', portugal: 'PT',
  romania: 'RO', russia: 'RU', serbia: 'RS', slovakia: 'SK', slovenia: 'SI', spain: 'ES', sweden: 'SE', switzerland: 'CH', turkey: 'TR', uk: 'GB',
}
const regions = new Intl.DisplayNames('cs', { type: 'region' })

export const cityName = (code: string) => names[code] ?? code

export function countryName(code: string): string {
  const country = countries[code]
  if (!country) return ''
  return ISO[country] ? (regions.of(ISO[country]) ?? country) : country
}

export function cityLabel(code: string): string {
  const country = countryName(code)
  return country ? `${cityName(code)} (${country})` : cityName(code)
}

export const byName = (a: string, b: string) => cityName(a).localeCompare(cityName(b), 'cs')
