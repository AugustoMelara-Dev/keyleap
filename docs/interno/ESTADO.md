# Estado

**Ola:** 6 · Todo lo que se puede hacer sin Augusto está hecho. La app, la página, el instalador y los borradores del lanzamiento están en la rama `claude/compassionate-cerf-hb4w7p`. Nada se publicó.

**Siguiente paso exacto:** el [pull request a `main`](https://github.com/AugustoMelara-Dev/keyleap/pull/1) está abierto. Augusto prueba en su laptop (`PROBAR-EN-MI-LAPTOP.md`), renombra el repo a `tagleap` y sigue `LANZAR.md`.

**Dónde está todo:** instalador y versión portable, artefacto `package` de la última corrida de `package`; video y capturas, artefacto `films` de la última de `windows`. Duran 7 días. Los números, en `mediciones.md`.

## Bloqueado por Augusto
1. **El nombre es TagLeap** (Augusto pidió que lo eligiera yo). Todo el código, la página y el instalador ya lo usan. Faltan dos cosas que son suyas: renombrar el repo en GitHub a `tagleap`, porque los enlaces ya apuntan ahí, y buscarlo en TMview y la USPTO, incluida la marca LEAPTAG de 2007. Está libre en crates.io, winget, npm y PyPI; el dominio tagleap.com es de un revendedor.
2. **La laptop:** dos monitores, teclado en español, apps con sesión y los tiempos de verdad.
3. **GitHub:** encender *Private vulnerability reporting* y confirmar la verificación en dos pasos, que SignPath pide.
4. **Publicar:** unir a `main`, la página, la versión, winget, SignPath y los anuncios.

## Las nueve metas

| Meta | Cómo quedó |
|---|---|
| 1. Menos de 100 ms el 95 % de las veces | **A medias.** VS Code cumple (61 a 72 ms). Explorador, 74 a 170; Edge con 300 enlaces, 107 a 139. Se midió en qué se va el tiempo (`mediciones.md`): casi todo es el otro programa. Frena lo que tarda cada programa en contestar, en máquinas sin placa de video |
| 2. En reposo | 0 % de procesador, 1.7 MB, 673 KB. Una medición de ARM64 dio 31 ms en 10 s |
| 3. 95 % de lo que se puede tocar | Explorador 95.8 %, VS Code 95.6 %, el resto 100 % |
| 4. Diez propiedades, 100 000 casos | Cero fallas |
| 5. 1 000 clics en Windows real | Ninguno equivocado, ninguna tecla perdida, la memoria no crece |
| 6. Nueve de diez a ciegas en cada superficie | **No se llegó** en las cinco rondas. Solo buscar tiene 9 |
| 7. Menos de 60 s hasta el primer clic | 12 s desde que se abre el instalador, en Actions. Falta contar la descarga, en la laptop |
| 8. 12 000 líneas o menos | 10 531 de código; 12 660 si se cuentan comentarios y renglones vacíos. Ningún archivo pasa de 500 |
| 9. Compilar siguiendo solo `CONTRIBUTING.md` | Un clon limpio pasa `cargo test` con los comandos de la guía, en Linux y en el Windows de Actions. Falta que lo haga una persona |

Últimas notas a ciegas: buscar 9, primer uso 8, cuadrícula 7, ajustes 7, etiquetas 6, página 6, teléfono 6, bandeja 5, instalador 5. Las del primer uso, ajustes, etiquetas, página y teléfono son de una quinta ronda, que el encargo no pedía. Después de esa ronda, Programas y Windows pasaron al mismo renglón que Atajos, y la página tiene una prueba para engañar a la app. Bandeja e instalador no se volvieron a juzgar; el instalador cambió después de su nota. Lo que esa ronda encontró y tenía razón se arregló, sin otra ronda después.

## Límites conocidos
- En WPF, un botón tapado por una capa que solo decora se activa igual.
- Una página congelada que cambia puede recibir un clic pensado para lo de antes.
- Dos monitores de verdad no se pueden probar en Actions.
- El resto, en `docs/compatibility.md`.

## Para retomar en una máquina nueva
```bash
cargo install cargo-xwin cargo-deny --locked
```
```bash
scripts/verify
```
Los artefactos de Actions se bajan con `gh api repos/augustomelara-dev/keyleap/actions/artifacts/<id>/zip`. No hizo falta la rama `evidence`.
