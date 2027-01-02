# Formát savu (`game.sii`)

Platí pro planner i import savu ve webové aplikaci VirtualTruck.

## Formát

- Soubor je zašifrovaný (`ScsC`) vždy, i s `uset g_save_format "2"` v `config.cfg`. Šifrování je u textového i binárního savu stejné.
- Po dešifrování je uvnitř:
  - s `g_save_format "2"` textový `SiiNunit`,
  - s výchozím `"0"` binární `BSII` (verze 3).
- Oficiální popis `BSII` od SCS neexistuje, komunita ho rozluštila z dat. Popisy se v detailech rozcházejí (34 vs. 39 datových typů), verze 1–3, zvlášť varianta `3nK` (hlavně lokalizace). Nástroje převádějí `BSII` zpět na textový `SiiNunit`.
- Převádíme crate [`decrypt_truck`](https://lib.rs/crates/decrypt_truck) (MIT): planner ho používá jako knihovnu, server jako CLI, takže oba čtou save stejným dekodérem. Knihovna pro PHP neexistuje. Další implementace: Go (`avoinescu/ets2-decrypt`), C++ (`liam-dong/SII-Decrypt-cpp`), TypeScript (`@trucky/sii-decrypt-ts`), původní SII_Decrypt v Pascalu (TheLazyTomcat).
- `decrypt_truck` 1.3.6 pojmenuje hodnoty všech výčtů (typ `0x37`) v jednom bloku podle prvního z nich. Týká se to `vehicle_cargo_accessory` (náklad na návěsu) a v ATS `car_job_log_entry`. Hra takový save odmítne (`The requested value 'area' is outside the domain of the attribute 'lashing_method'`, ETS2 1.62, 2. 1. 2027). Planner proto výčty knihovně předá jako čísla a pojmenuje je sám (`core/src/sii.rs`). CLI téže verze má chybu také.

## Co hra načte

- Hra načte textový save při obou nastaveních `g_save_format` (s `"0"` ověřeno v ETS2 2026-12-13), proto planner linku zapisuje vždy textově.
- S `"0"` hra po uložení zapsala save zase binárně.
- Neověřeno: ATS a starší verze formátu.
