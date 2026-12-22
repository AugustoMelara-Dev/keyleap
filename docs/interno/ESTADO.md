# Estado

**Ola:** 0 · Demostrar que se puede trabajar así.

**Siguiente paso exacto:** leer la corrida del workflow `windows` sobre el último commit, bajar el artefacto `evidence` y mirar las capturas. Si el escritorio no sirve, parar y explicarle a Augusto.

## Bloqueado por Augusto
Nada todavía.

## Hecho
- Kit de configuración, agentes, gancho de retomar y `scripts/verify`.
- Programa mínimo en `spikes/desktop-probe` y workflow `.github/workflows/windows.yml`.

## Para retomar en una máquina nueva
```bash
cargo install cargo-xwin cargo-deny --locked
```
```bash
scripts/verify
```
