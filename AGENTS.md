# VirtualTruck Planner

Desktopový plánovač autobusových linek a zájezdů pro **Euro Truck Simulator 2**
a nákladních zakázek pro **ETS2** i **American Truck Simulator**.
Vývojové UI běží i v prohlížeči. [README](README.md) popisuje použití a vývoj.
Všechny cesty jsou relativní k tomuto repozitáři. K běžnému vývoji nepotřebuješ
další repozitář.

## Než začneš pracovat se savem

1. **Navrhni trasu a čas odjezdu a počkej na schválení obojího.**
   Save zapisuj až na výslovný pokyn k zápisu. Volba v UI, návrh trasy
   ani samotné schválení času k zápisu neopravňují.
2. Ověř správnou hru, zavřenou hru, správný profil, zdrojový save, cílovou složku
   a položky fronty včetně odjezdů. Při změně zdroje ověř výběr znovu.
   Dialog upozorňuje na zavřenou hru, jádro běžící hru samo nezjišťuje.
3. Pro vývoj používej syntetická data nebo výslovně povolenou izolovanou
   kopii. Nespouštěj sběr, změny tras ani zápis jen kvůli analýze.
   Neukládej do Gitu savy, profily, uživatelské cesty ani databáze nabídek.
4. Zdroj ponech nedotčený. Výsledkem je nový očíslovaný save. Zápis dvou
   souborů není atomický. Při chybě ohlas případný neúplný výstup a bez pokynu
   nic nemaž. Po povoleném zápisu ověř `game.sii` a `info.sii` v nové
   složce, například pomocí `open_save` a kontroly metadat. Načtení nabídky
   ve hře ověřuje uživatel.
5. [Reset ekonomiky](docs/bus-offers.md) ruší zakázky. Bez výslovného
   pokynu ho nenastavuj.

## Vývoj v Dockeru

[Compose](compose.yaml) předává připojené adresáře přes `x-dev` oběma
službám, tedy i `server`. Vývojové nástroje jsou v [Dockerfile](Dockerfile).

| Proměnná na hostiteli | Výchozí cíl | Proměnná jádra | Pro vývoj a testy |
| --- | --- | --- | --- |
| `ETS2_DIR` | Skutečné profily ETS2 | `PLANNER_ETS2_DIR` | Izolovaná kopie profilů |
| `LINES_DIR` | Skutečná databáze linek | `PLANNER_DB` | Kopie adresáře s `eut2.jsonl` |
| `ATS_DIR` | Skutečné profily ATS | `PLANNER_ATS_DIR` | Izolovaná kopie profilů |
| `ATS_GAME_DIR` | Nainstalovaná ATS, jen pro čtení | `PLANNER_ATS_GAME_DIR` | Stačí výchozí, bez hry prázdná složka |
| `ETS2_GAME_DIR` | Nainstalovaná ETS2, jen pro čtení | `PLANNER_ETS2_GAME_DIR` | Stačí výchozí, bez hry prázdná složka |
| `ROUTES_DIR` | Trasy a vzdálenosti aplikace pro macOS | `PLANNER_ROUTES` | Kopie adresáře s `routes.json`, `ats-distances.json` a `eut2-distances.json` |

**Před každým příkazem `docker compose` včetně `run --rm server cargo test`
nastav `ETS2_DIR`, `LINES_DIR`, `ATS_DIR` a `ROUTES_DIR` na izolované kopie nebo syntetická data.**
Ověř i cesty uložené v UI a před zápisem skutečná připojení přes `docker inspect`.
Samostatné příkazy pro `web` spouštěj s `--no-deps`, aby se znovu nevytvořil
server. Instalaci a build prováděj v kontejneru, ať zachováš místní `node_modules`.

| Příkaz z kořene planneru | Předpoklady a účel |
| --- | --- |
| `docker compose up` | Izolované adresáře, vývoj na `http://localhost:5190` |
| `docker compose run --rm server cargo test` | Před PR spusť testy workspace. CI testuje jádro jen při vydání. |
| `docker compose run --rm server cargo check -p virtualtruck-planner` | Kontrola Tauri části v Linuxu |
| `docker compose run --rm --no-deps web npm ci` | Instalace podle `package-lock.json` |
| `docker compose run --rm --no-deps web npm run build` | TypeScript a Vite |

Webová služba při startu spouští `npm install` a `npm run dev`.
Po vývoji ověř i případné změny lockfilu. [package.json](package.json)
nemá samostatný lint ani testovací skript UI. Používej TypeScript strict,
React a stávající české texty. Rust používá edici 2021 a [Cargo workspace](Cargo.toml).

## Od UI do jádra

| Vrstva | Vstup a odpovědnost |
| --- | --- |
| React | [App.tsx](src/App.tsx) vybírá save, linku a frontu. [TourPlanner](src/TourPlanner.tsx) řeší památky, [WriteDialog](src/WriteDialog.tsx) potvrzení. |
| Adaptér | [api.ts](src/api.ts) vybírá Tauri nebo vývojový HTTP přenos. |
| Tauri 2 pro macOS | [main.rs](src-tauri/src/main.rs) předává `invoke('call', { cmd, args })` do spravované instance planneru a vrací `Result`. |
| Prohlížeč | [Vite](vite.config.ts) směruje `POST /api/{cmd}` na [dev-server](dev-server/src/main.rs) na `server:8787`. Jméno `server` poskytuje síť Compose. Při `npm run dev` na hostiteli ho proxy standardně nenajde. |
| Rust | [Planner::call](core/src/lib.rs) sdílí příkazy a Serde argumenty pro oba vstupy. |

Změnu příkazu ověř přes oba vstupy. Zachovej názvy argumentů v camelCase
podle Serde a skutečná pole odpovědí v TypeScriptu. Vývojový server má
přístup i k zapisujícím příkazům. Používej jej pouze v důvěryhodném lokálním
prostředí. Port UI zůstává na `127.0.0.1` a 8787 se na hostiteli nepublikuje.
Dev-server před voláním jádra kontroluje metodu, cestu, `Origin`, typ obsahu
a JSON (viz README). Při změně portu uprav i `ALLOWED_ORIGINS`. Tento server není API webové aplikace VirtualTruck.

## Formát, čtení a zápis

- Při změně [dekodéru](core/src/sii.rs) ověř [formát savu](docs/save-format.md)
  a testy textových i binárních vstupů. V [save.rs](core/src/save.rs)
  zachovej původní save a ověř oba soubory nového savu. Zápis není atomický.
- Při změně zdrojového savu vyprázdni frontu v UI. V `with_offers` ověř
  kolize slotů a zachování autobusu. V `with_offer` drž expiraci nabídky
  na `game_time + 3 × 1440`, posuň odpovídající událost a seřaď
  `economy_event_queue` podle času.

## Nabídky, databáze a uložené trasy

- [Sběr nabídek](core/src/collect.rs) v `offers` přijímá i nabídky zapsané
  plánovačem. Řetězec `source` odlišný od `"null"` nedokládá původ ani
  platnost města. Při změně deduplikace ověř kompatibilitu starších řádků.
- Při změně [úseků](core/src/lines.rs) a [zájezdů](core/src/tours.rs)
  prověř směry, ranky a trajekty. Výpočet i zápis linky volají `with_db`
  i při výběru nabídky ze savu. Otestuj chybějící databázi.
- Uložení [trasy](core/src/routes.rs) z nabídky hry může rozšířit JSONL
  přes `saveRoute` a `refreshDb`. I tento krok vyžaduje izolovaná data.

## Nákladní zakázky

- Pravidla v [freight.rs](core/src/freight.rs) popisují [zakázky](docs/freight-jobs.md) a jsou pro obě hry
  stejná, liší se data. Změnu ověř na obou hrách.
  Kombinaci, kterou hra nemá, musí odmítnout i samotný zápis, ne jen výběr v UI.
- `core/data/` je vygenerované, ručně ho neupravuj. Po změně nástroje nebo hry
  porovnej pravidla s nabídkami hry ve výslovně povolené kopii savu.
- [Vzdálenosti](core/src/distances.rs) od hry se nesmí smíchat s odhady. Zakázka
  zapsaná s odhadem se proto zapamatuje a ze savu se nesbírá.
- [Obrázky nákladů](core/src/icons.rs) se čtou až u hráče z nainstalované hry. Do repa,
  testů ani instalace je nedávej. Návěsy jsou [vlastní kresby](src/TrailerPicture.tsx).

## ETS2, čas a hranice podpory

- Převody [herního času](docs/game-time.md) ověř v [UI](src/format.ts)
  přes půlnoc. Zachovej rozdíl mezi dnem plánovaným v UI a časem
  `departure_time_of_day` zapsaným do nabídky.
- [Dovednosti](docs/bus-skills.md) a [nabídky](docs/bus-offers.md) odlišují
  pozorované časy od odhadů. Chybějící rank nedopočítávej procenty.
  Výklad dalších dovedností v [skills.ts](src/skills.ts) je částečně odvozený.
- Schematická mapa používá `src/map.json` a `src/viewpoints.json`. Postup
  obnovy v README vyžaduje výstup parseru TruckSim Maps pro Evropu, Node ≥ 24
  pro parser a Python 3 pro [mapu](tools/extract-map.py) a [památky](tools/extract-viewpoints.py).
  Ověř stejné měřítko a vazby na `cities.json` a `city_countries.json`.
- **V ATS planner zapisuje jen nákladní zakázky, v ETS2 zakázky i autobusy.** Přijetí
  obecné hlavičky SII neověřuje hru, zakázku do savu druhé hry odmítne až kontrola firem.
  Autobusový sběr, mapu ani časové předpoklady ETS2 na ATS nepoužívej.
- Planner používá `decrypt_truck` jako knihovnu. Webová aplikace VirtualTruck (neveřejný repozitář)
  volá samostatné CLI téhož projektu s pevně určenou verzí. Změny `sii.rs`
  se v aplikaci přímo neprojeví. Při změně verze knihovny v `Cargo.lock`
  ověř kompatibilitu s CLI aplikace podle [formátu savu](docs/save-format.md).

## Kontroly a vydávání

Zkontroluj testy v `core/src/` pro text a BSII s obálkou i bez ní,
neúplný vstup, deduplikaci, směry a ranky, zájezdy, více nabídek, prázdný
slot a nedotčený zdroj. Úspěšný test parseru nedokazuje načtení ve hře.

Při přípravě vydání zvyš v PR shodně verzi v [tauri.conf.json](src-tauri/tauri.conf.json),
[src-tauri/Cargo.toml](src-tauri/Cargo.toml) a [Cargo.lock](Cargo.lock) u balíčku
`virtualtruck-planner`. Pouhá změna instrukcí vydání nevyžaduje.
[Build](.github/workflows/build.yml) spouští jen push značky `v*`.
Značku vytvoř až na samostatný pokyn. Předem ověř, že commit patří do
`main` a značka odpovídá verzi. Workflow tyto podmínky nekontroluje.
Workflow na macOS testuje jádro, sestaví aplikaci a vytvoří GitHub Release.
Release nezakládej ručně. Ověř DMG, `latest.json` a podpis aktualizace.
Rozliš ad-hoc podpis aplikace od podpisu
aktualizací. Aktualizaci uživatel potvrzuje. Nezveřejňuj podpisové údaje.

## Git a pull requesty

- Ověř stav a aktuální `main`. Pracuj na samostatné větvi. Do chráněné
  `main` patří změny včetně dokumentace jen přes PR, i pro správce.
  Neobcházej ochranu, nepoužívej force push, nepřepisuj historii a nemaž `main`.
- Commity a název PR piš anglicky podle Conventional Commits, tělo PR česky.
  Zahrň jen soubory úkolu. Chraň místní data a soukromé údaje.
- Push pracovní větve, otevření či aktualizaci PR, sloučení a vytvoření
  značky proveď jen na výslovný pokyn pro danou akci a cíl. Nezapínej
  automatické sloučení. Před sloučením ověř cíl a kontroly konkrétního PR.
  Použij jen **Squash and merge**.
