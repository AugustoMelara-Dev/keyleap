# Estado

**Ola:** 6 · Todo lo que se puede hacer sin Augusto está hecho. La app, la página, el instalador y los borradores del lanzamiento están en la rama `claude/compassionate-cerf-hb4w7p`. Nada se publicó.

**Siguiente paso exacto:** Augusto prueba en su laptop (`PROBAR-EN-MI-LAPTOP.md`), elige el nombre y sigue `LANZAR.md`.

**Dónde está todo:** instalador y versión portable, artefacto `package` de la última corrida de `package`; video y capturas, artefacto `films` de la última de `windows`. Duran 7 días. Los números, en `mediciones.md`.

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
2. **La laptop:** dos monitores, teclado en español, apps con sesión y los tiempos de verdad.
3. **GitHub:** encender *Private vulnerability reporting* y confirmar la verificación en dos pasos, que SignPath pide.
4. **Publicar:** unir a `main`, la página, la versión, winget, SignPath y los anuncios.

## Las nueve metas

| Meta | Cómo quedó |
|---|---|
| 1. Menos de 100 ms el 95 % de las veces | **A medias.** VS Code cumple (48 a 65 ms). Explorador, 72 a 117; Edge, 95 a 150. Frena lo que tarda cada programa en contestar, en máquinas sin placa de video |
| 2. En reposo | 0 % de procesador, 1.7 MB, 673 KB. Una medición de ARM64 dio 31 ms en 10 s |
| 3. 95 % de lo que se puede tocar | Explorador 95.8 %, VS Code 95.6 %, el resto 100 % |
| 4. Diez propiedades, 100 000 casos | Cero fallas |
| 5. 1 000 clics en Windows real | Ninguno equivocado, ninguna tecla perdida, la memoria no crece |
| 6. Nueve de diez a ciegas en cada superficie | **No se llegó** en las cuatro rondas |
| 7. Menos de 60 s hasta el primer clic | 12 s desde que se abre el instalador, en Actions. Falta contar la descarga, en la laptop |
| 8. 12 000 líneas o menos | 10 206 de código; 12 275 si se cuentan comentarios y renglones vacíos. Ningún archivo pasa de 500 |
| 9. Compilar siguiendo solo `CONTRIBUTING.md` | Un clon limpio pasa `cargo test` con los comandos de la guía, en Linux y en el Windows de Actions. Falta que lo haga una persona |

Última ronda de jueces: buscar 9, cuadrícula 7, primer uso 7, ajustes 7, página 7, etiquetas 6, teléfono 6, bandeja 5, instalador 5. Lo que más pidieron: ordenar las etiquetas en barras apretadas, achicar la cuadrícula a 175 %, etiquetas más grandes en el primer uso, íconos en la lista de programas y un desinstalador con ícono.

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
