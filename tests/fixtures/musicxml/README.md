# MusicXML fixtures

| Folder | What |
|---|---|
| `written/` | The writer's output for each spec example and render fixture (`musicxml-fixtures` rewrites them) |
| `suite/` | The unofficial MusicXML test suite by Reinhold Kainhofer, as kept in LilyPond's `input/regression/musicxml/` at commit `90e263236d437edd7a888cf0211fd9816767349d` (2026-11-26), the `.xml` files only. MIT licensed; its licence is `suite/LICENSE`. `99a` and `99b` are exports from Sibelius (Dolet 3) |
| `exports/` | Files exported from notation programs. Add any `.xml` or `.musicxml` file here, then run `musicxml-read-fixtures` and review its expected Breve |
| `read/` | What each file of `suite/` and `exports/` reads as: what was skipped as `%` comments, then the Breve (`musicxml-read-fixtures` rewrites them) |
