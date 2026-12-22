# Estado

**Ola:** 1 · Demostrar que es rápido. La ola 0 cerró: el escritorio de `windows-latest` sirve.

**Siguiente paso exacto:** leer `draw.txt`, `read.txt` y `act.txt` del artefacto `evidence` de la última corrida del workflow `windows`, y escribir los números en `docs/interno/mediciones.md`.

## Bloqueado por Augusto
1. **El nombre.** Mientras tanto sigue Keyleap, que está libre en crates.io y winget. Tiene dos repos chicos con el mismo nombre en GitHub y se parece a keyhop, un rival. Las diez opciones, de mejor a peor:

| Nombre | Cómo suena | GitHub | crates.io | winget |
|---|---|---|---|---|
| **TagLeap** (la que recomiendo) | tag-lip | 0 | libre | libre |
| TagHop | tag-jop | 1, plugin de Neovim, 0 estrellas | libre | libre |
| HintTap | jint-tap | 0 | libre | libre |
| LetterTag | léter-tag | 0 | libre | libre |
| TapHint | tap-jint | 0 | libre | libre |
| TagReach | tag-rich | 0 | libre | libre |
| LetterHop | léter-jop | 0 exactos, una app probable | libre | libre |
| HandTap | jand-tap | 0 | libre | libre |
| TapReach | tap-rich | 1, 0 estrellas | libre | libre |
| LetterTap | léter-tap | 1, 0 estrellas | libre | libre |

   Nadie buscó en registros de marcas: hay que hacerlo antes de publicar.

## Hecho
- Kit, agentes, gancho de retomar y `scripts/verify`.
- Nivel 2 demostrado: https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51187116197
- Investigación en `docs/interno/investigacion.md`.

## Para retomar en una máquina nueva
```bash
cargo install cargo-xwin cargo-deny --locked
```
```bash
scripts/verify
```
Los artefactos de Actions se bajan con `gh api repos/augustomelara-dev/keyleap/actions/artifacts/<id>/zip`. No hizo falta la rama `evidence`.
