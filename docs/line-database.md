# Databáze linek (`eut2.jsonl`)

Nabídky autobusových linek a zájezdů nasbírané ze savů profilu. Soubor není součástí repa.

## Kdo ji píše

- Jen planner (`core/src/collect.rs`, tlačítko „Aktualizovat databázi linek“): projde savy profilu, vybere bloky `line_offer_data` a **připíše na konec** jen nabídky, které v databázi ještě nejsou.
- Duplicita = shoda celé nabídky **kromě `expiration_time`** (ten se mění s každou obměnou slotu).
- Přeskakuje prázdné sloty (`source: null`) a savy, které nejde přečíst. Textové i binární savy čte (od 0.4.0).
- Nezapisuje `bus_name` a `departure_time_of_day`: planner je bere jen z vybraného savu, historie nemá smysl.
- Z terminálu přes běžící dev-server (`docker compose up`); projde všechny savy vedle zadaného:

  ```sh
  curl -X POST localhost:5190/api/update_db -d '{"save":"/ets2/profiles/<hex profilu>/save/autosave","db":"/data/eut2.jsonl"}'
  ```

## Formát

JSON Lines, UTF-8, jeden řádek = jedna nabídka. Všechny hodnoty uvnitř `offer` jsou **řetězce** (tak, jak jsou v savu), čísla je potřeba převést.

```json
{"seen_game_time": 2518991, "save": "121", "offer": {"type": "regular", "source": "bus_stop.city.tekirdag", "saved_targets": ["city.edirne", "city.bucuresti"], "targets_distances": ["194", "426"], "targets_times": ["180", "475"], "targets_ferry_times": ["0", "0"], "targets_base_times": ["147", "392"], "expiration_time": "2519046", "tight_schedule_rank": "0", "satisfaction_decrease_rank": "0", "low_acceleration_rank": "0"}}
```

### Řádek

| Pole | Typ | Význam |
|---|---|---|
| `seen_game_time` | int | herní čas savu (`game_time`, minuty), ve kterém byla nabídka poprvé viděna |
| `save` | string | název složky savu (`121`, `autosave_job_5` …) |
| `offer` | object | nabídka, viz níže |

### Nabídka (`offer`)

| Pole | Význam |
|---|---|
| `type` | `regular` (linka) nebo `tourist` (zájezd) |
| `source` | výchozí zastávka, `bus_stop.city.<město>` |
| `saved_targets[]` | cíle v pořadí jízdy: `city.<město>`, u zájezdu `viewpoints.<id>` |
| `targets_distances[]` | km každého úseku (od předchozí zastávky) |
| `targets_times[]` | plánovaný čas úseku v minutách (to, co hra nabízí) |
| `targets_base_times[]` | základní čas úseku v minutách (odhad jízdy) |
| `targets_ferry_times[]` | z toho minut na trajektu (0 = bez trajektu) |
| `expiration_time` | herní čas, kdy nabídka vyprší (minuty) |
| `tight_schedule_rank` | 0–3 |
| `satisfaction_decrease_rank` | 0–3 |
| `low_acceleration_rank` | 0–3 |

Pole `targets_*` jsou paralelní se `saved_targets`: index *i* popisuje úsek z předchozí zastávky (u *i* = 0 ze `source`) do `saved_targets[i]`.

Herní čas je v CEST, viz [game-time.md](game-time.md). Jak časy závisí na ranku, je v [bus-skills.md](bus-skills.md).
