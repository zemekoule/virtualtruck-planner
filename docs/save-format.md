# Formát savu (`game.sii`)

Platí pro ETS2 i ATS. Čte ho planner (nabídky linek) i import savu ve webové aplikaci [virtualtruck-app](https://github.com/zemekoule/virtualtruck-app).

## Šifrování a formát

- Soubor je zašifrovaný vždy (`ScsC`), i s `uset g_save_format "2"` v `config.cfg`: AES-256-CBC, klíč `2a5fcb1791d22fb60245b3d8369ed0b2c27371563fbf1f3c9edf6b11825a5d0a`, IV v bajtech 36–52, data od bajtu 56, uvnitř zlib.
- Po dešifrování je uvnitř:
  - s `g_save_format "2"` textový `SiiNunit`,
  - s výchozím `"0"` binární `BSII` (verze 3).
- Šifrování `ScsC` je u textového i binárního savu stejné; `BSII` je až uvnitř po dešifrování a rozbalení.
- Formát se rozpoznává u každého souboru zvlášť podle prvních bajtů (`ScsC`, `SiiNunit`, `BSII`), proto fungují i smíšené savy (část binárních, část textových po přepnutí nastavení).

## Binární `BSII`

- Oficiální popis od SCS neexistuje, komunita formát rozluštila z dat. Popisy se v detailech rozcházejí (34 vs. 39 datových typů), verze 1–3, zvlášť varianta `3nK` (hlavně lokalizace).
- Nástroje převádějí `BSII` zpět na textový `SiiNunit`, takže parser textu funguje beze změny.
- Používáme crate [`decrypt_truck`](https://lib.rs/crates/decrypt_truck) (MIT): planner jako knihovnu, server jako CLI `decrypt_truck <vstup> <výstup>`.
- Výstup `decrypt_truck` se od textu, který zapisuje hra, liší:
  - jednoduché řetězce píše bez uvozovek (`name: test`), hra s uvozovkami,
  - znaky mimo ASCII píše jako UTF-8, hra jako `\xNN` – planner je převádí zpět.
- Na zkráceném souboru dekodér spadne (panic), proto planner volání obaluje.
- Další implementace: Go (`avoinescu/ets2-decrypt`), C++ (`liam-dong/SII-Decrypt-cpp`), TypeScript (`@trucky/sii-decrypt-ts`), původní SII_Decrypt v Pascalu (TheLazyTomcat). Pro PHP knihovna není.

## Co hra načte

- Hra načte textový save při obou nastaveních `g_save_format` (s `"0"` ověřeno v ETS2 2026-12-13), proto planner linku zapisuje vždy textově.
- Po uložení hra save zapíše znovu ve formátu podle nastavení.
- Neověřeno: ATS a starší verze formátu.

## Profil

- Složka profilu je jméno profilu v UTF-8 jako hex velkými písmeny (`abc` → `616263`), v `profiles/` nebo `steam_profiles/` (Steam Cloud).
- „Pokračovat“ ve hře načte autosave; jiný save je potřeba vybrat v „Načíst hru“.
