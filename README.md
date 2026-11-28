# virtualtruck planner

Aplikace pro Euro Truck Simulator 2: z databáze autobusových linek poskládá vlastní linku město po městě a zapíše ji do nového savu jako nabídku linky ve výchozím městě.

- Linka nahradí jednu pravidelnou nabídku (`line_offer_data`, typ `regular`) ve výchozím městě a vydrží v nabídce 3 herní dny.
- Úseky (vzdálenost, čas, trajekt) jsou jen ty, které hra někdy nabídla se zvoleným stupněm náročného jízdního řádu (`tight_schedule_rank`), časy se podle něj liší. Stupně dalších dvou dovedností se do nabídky jen zapíšou.
- Původní save zůstává beze změny, linka se zapíše do nové očíslované složky v `save/`. Ve hře ji vyber v „Načíst hru“, „Pokračovat“ načte autosave.
- Hra musí být při zápisu zavřená a save v textovém formátu (`uset g_save_format "2"` v `config.cfg`).
- Databáze linek (`eut2.jsonl`, jeden řádek `{"offer": {…}}` na nabídku ze savu) není součástí repa.

## Struktura

- `core/` – jádro v Rustu: dešifrování savu, úseky z databáze, zápis linky.
- `src/` – rozhraní (Vite + React + TS).
- `src-tauri/` – aplikace pro macOS (Tauri 2), volá jádro.
- `dev-server/` – jádro přes HTTP, aby rozhraní šlo při vývoji spustit v prohlížeči.

## Vývoj

Vše běží v Dockeru, na počítači není potřeba Rust ani Node.

```sh
docker compose up
```

Rozhraní je na http://localhost:5190. Do kontejneru se připojí složka ETS2 (výchozí `~/Library/Application Support/Euro Truck Simulator 2`, jinak `ETS2_DIR`) a složka s databází linek (výchozí `../linky`, jinak `LINES_DIR`). **Zápis jde do skutečného profilu**, na zkoušení nastav `ETS2_DIR` na kopii.

Testy a kontrola Tauri části:

```sh
docker compose run --rm server cargo test
docker compose run --rm server cargo check -p virtualtruck-planner
```

## Build

Aplikaci pro macOS staví GitHub Actions (`.github/workflows/build.yml`) po pushi značky `v*`, `.dmg` je pak v Releases. Aplikace není podepsaná: při prvním spuštění ji povol v Nastavení → Soukromí a zabezpečení → „Přesto otevřít“.

Verze je v `src-tauri/tauri.conf.json`.
