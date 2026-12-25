# Lanzar

Lo que hacés vos, en orden. Nada de esto está hecho y nada se publica solo.

## Una semana antes

1. **El nombre es TagLeap.** Antes de publicar, buscalo en [TMview](https://www.tmdn.org/tmview/) y en la [USPTO](https://tmsearch.uspto.gov). Mirá también LEAPTAG, serie 77217349, una marca de software de 2007: hay que ver si sigue viva. Si algo choca, `scripts/rename OtroNombre` lo cambia en todo.
2. **Renombrá el repo en GitHub** a `tagleap` (**Settings → General**). Los enlaces ya usan esa dirección y no abren hasta entonces. GitHub redirige la vieja.
3. Hacé `PROBAR-EN-MI-LAPTOP.md` y arreglá lo que salga. Poné los tiempos de tu laptop en `docs/compatibility.md`.
4. Activá la verificación en dos pasos de tu cuenta: https://github.com/settings/security
   Y en el repo, **Settings → Security → Private vulnerability reporting → Enable**: `SECURITY.md` manda a usar ese botón y hoy está apagado.

## Unir

5. El pull request a `main` ya está abierto: https://github.com/AugustoMelara-Dev/keyleap/pull/1. Esperá que `verify`, `windows` y `matrix` queden en verde.
6. En la rama, antes de unir, borrá lo interno. Guardá una copia fuera del repo de `lanzamiento.md`, `primeras-tareas.md`, `signpath.md` y este archivo.
```bash
git rm -r docs/interno
```
   Quitá también las menciones a `docs/interno` de `CLAUDE.md`, el gancho `.claude/hooks/retomar.mjs` y su entrada en `.claude/settings.json`. Sigue en el historial de git: no hay nada privado ahí.
7. Uní con **Squash and merge** si querés un historial de un solo commit, o con **Create a merge commit** para conservar los pasos.

## La página

8. **Settings → Pages → Source: GitHub Actions**.
9. **Actions → pages → Run workflow**. Queda en https://augustomelara-dev.github.io/tagleap/. Abrila en la PC y en el teléfono.
10. En la portada del repo, al lado de **About**, poné la descripción («Every button gets a letter. Type it and it's clicked.»), la dirección de la página y los temas `windows`, `accessibility`, `keyboard`, `rust`, `productivity`.

## La versión

11. En `CHANGELOG.md`, cambiá **Unreleased** por la versión y la fecha.
12. **Actions → release → Run workflow**. Prueba, compila, instala y desinstala, y deja un **borrador** que solo ves vos.
13. En **Releases**, abrí el borrador, bajá el instalador, instalalo en tu laptop y leé el texto. Si está bien, **Publish release**.
14. Comprobá el origen de lo que bajaste:
```bash
gh attestation verify TagLeap-0.1.0-setup.exe --repo AugustoMelara-Dev/tagleap
```

## winget

15. De la misma corrida bajá el artefacto `winget`: son los tres archivos listos. Probalos en tu laptop, en la carpeta donde los descomprimiste:
```bash
winget validate .
```
16. Hacé un fork de https://github.com/microsoft/winget-pkgs, copiá los tres archivos en `manifests/a/AugustoMelara/TagLeap/0.1.0/` y abrí el pull request. La revisión puede tardar días.
17. Hasta que lo acepten, `winget install` no anda. Si lanzás antes, sacá ese comando de los dos README y dejá solo la descarga.

## El día

18. Abrí las diez tareas de `primeras-tareas.md` como issues, con las etiquetas `good first issue` y `help wanted`.
19. Reescribí los borradores de `lanzamiento.md` con tus palabras. Publicá primero en Show HN, un día de semana a la mañana de Estados Unidos, y quedate dos o tres horas contestando.
20. Reddit y X al día siguiente, con lo que hayas aprendido. En Reddit, leé antes las reglas de cada comunidad sobre mostrar lo propio.

## Después

21. Cuando la versión lleve un tiempo publicada y con uso, pedí la firma con `signpath.md`.
22. Borrá la rama de trabajo desde GitHub.
