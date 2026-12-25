# Solicitud a SignPath Foundation

[LEÍDO] https://signpath.org/terms el 25 de diciembre de 2026. Firma gratis para proyectos abiertos. **No sirve para el primer día:** pide que el proyecto ya haya publicado una versión en la misma forma que se va a firmar. El formulario de https://signpath.org/apply no se pudo leer sin navegador.

| Pide | Cómo estamos |
|---|---|
| Licencia aprobada por la OSI y nada propietario adentro | MIT. Las letras son SIL OFL |
| Mantenimiento activo | Sí |
| Una versión ya publicada, descrita en su página de descarga | Falta: es el paso de lanzar |
| Verificación en dos pasos para todos | **Lo confirma Augusto** en https://github.com/settings/security |
| Autores, revisores y quien aprueba, por nombre | Augusto en los tres |
| Compilación desde el código, sin pasos a mano | `.github/workflows/release.yml` |
| Texto de la política en la página del proyecto | El de abajo. Va en el README recién cuando acepten |

```markdown
## Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- Authors, reviewers and approvers: [Augusto Melara](https://github.com/AugustoMelara-Dev)
- This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.
```

**Para el texto de la solicitud:**

> TagLeap is a small, MIT-licensed accessibility tool for Windows. It puts a letter on every clickable element so that people can click without a mouse. Because it reads the keyboard while labels are on screen, users rightly want to know who built it, and a signature is what they miss most. Releases are built by a public GitHub Actions workflow from the repository, with SHA-256 sums and build provenance. It has no network code and no telemetry.

Con la firma se puede pedir después `uiAccess`, que permite tocar programas de administrador. Microsoft lo reserva para tecnología de asistencia y exige instalar en Program Files: sería otra decisión.
