<!-- AGENTS-GENERATED-START -->

# VirtualTruck Planner

Desktopový plánovač autobusových linek a zájezdů pro **Euro Truck Simulator 2**.
Vývojové UI běží i v prohlížeči. [README](README.md) popisuje použití a vývoj.
Všechny cesty jsou relativní k tomuto repozitáři. K běžnému vývoji nepotřebuješ
další repozitář.

## Než začneš pracovat se savem

1. **Navrhni trasu a čas odjezdu a počkej na schválení obojího.**
   Save zapisuj až na výslovný pokyn k zápisu. Volba v UI, návrh trasy
   ani samotné schválení času k zápisu neopravňují.
2. Ověř ETS2, zavřenou hru, správný profil, zdrojový save, cílovou složku
   a položky fronty včetně odjezdů. Při změně zdroje ověř výběr znovu.
   Dialog upozorňuje na zavřenou hru, jádro běžící hru samo nezjišťuje.
3. Pro vývoj používej syntetická data nebo výslovně povolenou izolovanou
   kopii. Nespouštěj sběr, změny tras ani zápis jen kvůli analýze.
   Neukládej do Gitu savy, profily, uživatelské cesty ani databáze nabídek.
4. Zdroj ponech nedotčený. Výsledkem je nový očíslovaný save. Zápis dvou
   souborů není atomický. Při chybě ohlas případný neúplný výstup a bez pokynu
   nic nemaž. Po povoleném zápisu ověř oba soubory a načtení nové nabídky.
   Ve hře se vybírá přes „Načíst hru“, volba „Pokračovat“ načítá autosave.

## Vývoj v Dockeru

[Compose](compose.yaml) a [Dockerfile](Dockerfile) obsahují Node 24, Rust
a linuxové závislosti ke kontrole Tauri. Zkontroluj všechny následující mounty
**před spuštěním**. Výchozí hodnoty mohou zasáhnout skutečná uživatelská data.

| Nastavení hostitele | Cesta v kontejneru | Co ověřit |
| --- | --- | --- |
| `ETS2_DIR` | `/ets2` | Testovací kopie profilů ETS2, v jádře `PLANNER_ETS2_DIR` |
| `LINES_DIR` | `/data` | Oddělená databáze, `PLANNER_DB` míří na `/data/eut2.jsonl` |
| `ROUTES_DIR` | `/routes` | Oddělené trasy, `PLANNER_ROUTES` míří na `/routes/routes.json` |

V samostatném klonu nastav vlastní adresáře. Ověř také cesty uložené v UI,
které mohou přežít změnu prostředí. Před zápisem ověř skutečné mounty
běžícího kontejneru přes `docker inspect`. Při samostatném spouštění
`docker compose run` pro službu `web` použij `--no-deps`. Jinak může
`depends_on` znovu vytvořit server s výchozím profilem.

| Příkaz z kořene planneru | Předpoklady a účel |
| --- | --- |
| `docker compose up` | Izolované adresáře, vývoj na `http://localhost:5190` |
| `docker compose run --rm server cargo test` | Testy workspace v připraveném vývojovém obrazu |
| `docker compose run --rm server cargo check -p virtualtruck-planner` | Kontrola Tauri části v Linuxu |
| `cargo test -p planner_core` | Před PR spusť testy jádra lokálně. CI je spouští pouze při vydání. |
| `npm ci` | Instalace podle `package-lock.json` v samostatném prostředí s Node 24 |
| `npm run build` | Po instalaci závislostí provede TypeScript a Vite |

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
| Prohlížeč | [Vite](vite.config.ts) směruje `POST /api/{cmd}` na [dev-server](dev-server/src/main.rs) na portu 8787. Chyba je HTTP 400 s polem `error`. |
| Rust | [Planner::call](core/src/lib.rs) sdílí příkazy a Serde argumenty pro oba vstupy. |

Změnu příkazu ověř přes oba vstupy. Zachovej názvy argumentů v camelCase
podle Serde a skutečná pole odpovědí v TypeScriptu. Vývojový server má
přístup i k zapisujícím příkazům. Používej jej pouze v důvěryhodném lokálním
prostředí. Tento server není API webové aplikace VirtualTruck.

## Formát, čtení a zápis

- [Formát savu](docs/save-format.md) porovnej s [dekodérem](core/src/sii.rs).
  `decode` kontroluje délku obálky `ScsC`, použije AES-256-CBC a zlib.
  Pro binární `BSII` volá `decrypt_truck` a zachytává paniku převodníku.
  Ověř hlavičku `SiiNunit`, escapování a poškozený vstup. Dekodér může
  přijmout také již rozbalená testovací data.
- [save.rs](core/src/save.rs) hledá `profiles` i `steam_profiles` a pro seznam
  načítá metadata z `info.sii`. `open_save` čte `game.sii`. `Save::parse`
  potřebuje `game_time`. Pro použitelné sloty spojuje `bus_stop`,
  `lines_offer`, `line_offer_data` se správným typem a neprázdným `bus_name`
  a odpovídající `economy_event` podle města a indexu.
- `write` znovu otevírá zdroj. `new_offer` sestaví nabídky a `with_offers`
  rezervuje explicitně zvolené sloty před automatickým výběrem. Odmítá
  prázdnou frontu, duplicitní sloty a nedostatek vhodných nabídek.
  Při změně savu se musí fronta v UI vyprázdnit.
- `with_offer` ověřuje neprázdnou trasu, odjezd v rozsahu 0–1439 minut,
  ranky 0–3 a slot správného typu ve výchozím městě. Zachovej autobus,
  návaznost polí cílů, vzdáleností, časů a trajektů. Expirace je
  `game_time + 3 × 1440`. Posuň i příslušnou událost, zachovej odkazy
  a seřaď `economy_event_queue` podle času.
- `write_new` vytvoří vedle zdroje další číselný adresář a zapíše textové
  `game.sii` a `info.sii` s upraveným názvem. Ověř, že původní soubory
  zůstaly stejné. Automatické zpětné čtení výsledku ani úklid po chybě
  nejsou součástí tohoto zápisu.

## Nabídky, databáze a uložené trasy

- `update_db` prochází sousední savy profilu. [collect.rs](core/src/collect.rs)
  přeskočí nečitelné savy a počítá je v `unreadable`. Funkce `offers` přijme
  z bloku `line_offer_data` nabídku, pokud je `source` řetězec jiný než
  `"null"`. Neověřuje město ani původ nabídky. Do databáze se tak může
  dostat i nabídka zapsaná plánovačem.
- `collect` vytvoří chybějící databázi. Nové řádky připojuje jako JSON
  s `seen_game_time`, `save` a `offer`. Nezapisuje `bus_name` ani
  `departure_time_of_day`. Při deduplikaci ignoruje také `expiration_time`.
- `with_db` používá cestu a čas změny jako klíč cache. Ověř společné čtení
  starých a nových řádků. Při shodě klíče úseku či zájezdu může pozdější
  řádek nahradit dřívější hodnotu v paměti.
- [Segments](core/src/lines.rs) ukládá směrované úseky podle ranku, zdroje
  a cíle. `fastest` hledá Dijkstrovým algoritmem nejnižší součet časů
  úseků včetně trajektů. `route_with` dává přednost úsekům z vybrané
  nabídky při shodě ranku. Kód `route` i zápis linky přesto otevírají
  databázi. Rozliš chybějící úsek a chybějící soubor.
- [Tours](core/src/tours.rs) vyžadují trasu město → památka → původní
  město. Vybraný zájezd musí odpovídat slotu i památce. Jádro vynutí
  `tight_schedule_rank` nula. UI načítá zájezdy z databáze i ze savu.
- [routes.rs](core/src/routes.rs) ukládá do `routes.json` název, města
  a ranky. Stejný název nahradí předchozí trasu. `saveRoute` u nabídky
  hry nejprve spustí `refreshDb`. I uložení trasy tedy může rozšířit JSONL.

## ETS2, čas a hranice podpory

- [Herní čas](docs/game-time.md) je v minutách, save a jízdní řád ETS2
  používají CEST. Rozliš místní palubní čas. [Výpočet dne](src/format.ts)
  vychází z pozorování ETS2. Vybraný den ovlivňuje plán a varování v UI.
  Do nabídky jde jen `departure_time_of_day`. Zachovej třídenní platnost
  na obou stranách a ověř přechod půlnoci. UI přičítá 15 minut za mezizastávku
  linky a u zájezdů kontroluje pobyt a otevírací dobu.
- [Dovednosti](docs/bus-skills.md) a [nabídky](docs/bus-offers.md) odlišují
  pozorované časy od odhadů. Chybějící rank nedopočítávej procenty.
  Výklad dalších dovedností v [skills.ts](src/skills.ts) je částečně odvozený.
- Schematická mapa používá `src/map.json` a `src/viewpoints.json`. Postup
  obnovy v README vyžaduje výstup parseru TruckSim Maps pro Evropu, Node ≥ 24
  pro parser a Python 3 pro [mapu](tools/extract-map.py) a [památky](tools/extract-viewpoints.py).
  Ověř stejné měřítko a vazby na `cities.json` a `city_countries.json`.
- **ATS planner nepodporuje.** Přijetí obecné hlavičky SII neověřuje hru.
  Na ATS nepoužívej zápis, sběr, mapu ani časové předpoklady ETS2.
  Společným konzumentem formátu je [VirtualTruck App](https://github.com/zemekoule/virtualtruck-app),
  která volá CLI dekodéru. Při změně formátu požaduj kontrolu importu pro
  obě hry a uveď, pokud pozitivní vzorek ATS nebyl ověřen.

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
Na macOS spouští testy jádra a Tauri build s `npm run build`. Ověř DMG,
`latest.json` a podpis aktualizace. Rozliš ad-hoc podpis aplikace od podpisu
aktualizací. Aktualizaci uživatel potvrzuje. Nezveřejňuj podpisové údaje.

## Postup při změně

- Před významnou změnou navrhni plán. Zjisti, kdo data vytváří a kdo je čte.
  Zachovej kompatibilitu se staršími daty, případné výjimky prober předem.
- U společného kódu ověř ETS2 i ATS. U specializované funkce prověř i to,
  co se stane při použití s druhou hrou. Neodvozuj podporu z názvu souboru.
- Rozliš implementaci, pozorování ve hře a hypotézu. Ověřená pozorování
  zaznamenej s hrou, verzí a rozsahem ověření do příslušné dokumentace.
- Měň jen soubory úkolu. Bez výslovného zadání neupravuj další repozitáře.
  Chybí-li související projekt, uveď, co v něm zbývá zkontrolovat.
- Proveď relevantní kontroly a aktualizuj dotčenou dokumentaci. V závěru
  odděl provedené testy od doporučených a shrň dopady na obě hry i další projekty.

## Git a pull requesty

Tento postup platí i pro změny dokumentace.

1. Před prvním zápisem ověř kořen a stav repozitáře, příslušnost souborů,
   cílovou větev `main` a aktuální vzdálenou revizi. Zachovej cizí změny.
   Vytvoř samostatnou pracovní větev z aktuálního `main` nebo ověř existující
   větev téhož úkolu. Pokud to bezpečně nejde, v tomto repozitáři nezapisuj.
2. Nikdy nezapisuj přímo do cílové větve. Chráněná `main` vyžaduje PR i pro
   správce a při 0 požadovaných schváleních. Neobcházej ani nevypínej ochranu.
   Přímý push do `main`, smazání `main`, force push a přepis historie jsou zakázané.
3. Každý dotčený repozitář má vlastní větev, commity a PR. Po kontrolách
   projdi rozdíl včetně nových souborů a přidej jmenovitě jen schválené cesty.
   Vynech vnořené repozitáře, lokální data a tajné údaje. Ověř identitu autora.
   Commity i název PR piš anglicky podle Conventional Commits.
4. Nejdřív commit, potom samostatně kontrola změn a bezpečnosti. Před každým
   PR použij `/code-review` a `/security-review`, jsou-li dostupné. Jinak proveď
   obě kontroly ručně a uveď omezení. Ověř nálezy a ukaž je s opravami a návrhem PR.
5. Ověř vzdálený repozitář. Push, otevření i aktualizaci PR proveď jen
   s výslovným souhlasem uživatele pro danou akci, repozitář a větev.
   Odešli jen pracovní větev. Pokud už pro úkol existuje PR do `main`,
   aktualizuj ho. Jinak otevři nový PR do `main`. Při neúspěchu
   zachovej práci a popiš přesný stav. Ověř obě větve, seznam souborů a kontroly.
6. Tělo PR piš česky. Shrň účel, změny, provedené i vynechané kontroly,
   dopady na ETS2, ATS a další projekty a případné pořadí souvisejících PR.
   Do veřejných PR nevkládej soukromé odkazy ani interní údaje.
7. Připrav předání pro nezávislý audit před sloučením. Nezapínej automatické
   sloučení. Samotné schválení práce ani nulový počet recenzí neopravňují ke sloučení.
   Teprve na výslovný pokyn ke konkrétnímu PR znovu ověř cíl a kontroly
   a použij výhradně **Squash and merge**. GitHub po sloučení automaticky
   smaže vzdálenou pracovní větev. Lokální větev bez pokynu nemaž.

<!-- AGENTS-GENERATED-END -->
