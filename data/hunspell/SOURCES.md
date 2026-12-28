# Hunspell dictionary sources

Bundled dictionaries used by `kibo_core::hunspell` (completion plan Phase 5,
KBoard port K2). Both are embedded into the binary and also shipped in
`data/hunspell/` for the install script.

| Files | Source | Licence |
| --- | --- | --- |
| `en_US.aff`, `en_US.dic`, `README_en_US.txt` | SCOWL en_US dictionary from LibreOffice `dictionaries` repository (`en/`), https://github.com/LibreOffice/dictionaries | GPL-2.0 / LGPL-2.1 / MPL-1.1 (tri-licensed; see `README_en_US.txt`) |
| `ar.aff`, `ar.dic`, `README_ar.txt`, `COPYING.txt` | Ayaspell Arabic dictionary from LibreOffice `dictionaries` repository (`ar/`), https://github.com/LibreOffice/dictionaries | GPL-3.0 / LGPL-2.1 / MPL-1.1 / AGPL-3.0 (see `COPYING.txt`) |

Downloaded on 2026-12-28 from the `master` branch. `kibo_core::hunspell`
performs affix analysis (prefix, suffix, crossing prefix+suffix, `AF` aliases
and continuation flags); compound rules and suggestion `REP` tables are
ignored.
