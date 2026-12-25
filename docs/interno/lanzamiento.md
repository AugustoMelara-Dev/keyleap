# Lanzamiento

Borradores para que los reescribas con tus palabras. Nada de pedir ni comprar estrellas, y nada de «el primero» o «el único»: hay varias herramientas parecidas. Los números salen de `mediciones.md`; antes de publicar, cambiá los del runner por los de tu laptop.

## Material

| Qué | Dónde |
|---|---|
| GIF de 10 segundos | `docs/media/tagleap.gif` |
| Video de 30 segundos | artefacto `films` de la corrida que dice `ESTADO.md` |
| Página para probarla sin instalar | https://augustomelara-dev.github.io/tagleap/ |

## Show HN

**Title:** Show HN: TagLeap – click anything in Windows by typing the letter on it

> Hi, I'm a student in Honduras. I wanted to stop reaching for the touchpad, so I made this.
>
> You press Alt+. and every button, link and field in the window gets a small label with one or two letters. You type them and it's clicked. There's also search by name, and a grid for programs that don't say what's inside them.
>
> The part I worked on most is that it never clicks the wrong thing. Before each click it checks that the button is still there, is the same one and has nothing on top. If not, it cancels and says so.
>
> It reads the keyboard, so I tried to earn that: the hook only exists while labels are on screen, there's no network code, and SECURITY.md says in which file to check each claim.
>
> You can try it in the browser first; the page runs the same Rust code compiled to WASM: https://augustomelara-dev.github.io/tagleap/
>
> It isn't signed yet, so Windows warns you. It's MIT. Similar tools exist (Homerow on the Mac, mousemaster, Neru, hunt-and-peck) and I learned a lot from what their users ask for. I'd love to know in which programs it fails for you.

## Reddit (r/windows, r/commandline, r/RSI, r/rust)

**Title:** I made a free tool to click anything in Windows from the keyboard

> Press Alt+. and every button gets a letter. Type it and it's clicked. I made it because the touchpad was slowing me down and hurting my wrist a bit *(Augusto: dejá esto solo si es verdad)*.
>
> Free, open source, no account, no network. It asks each program for its buttons the same way screen readers do, so it works in most of them, and there's a grid for the rest. It can't click on programs running as administrator.
>
> Windows will warn you because it isn't signed. You can try it in the browser first: [link]. Tell me where it breaks.

En r/rust, sumá un párrafo técnico: sin entorno gráfico, un solo `crate` de dependencia, núcleo sin Windows que corre también en la página, y propiedades con 100 000 secuencias al azar.

## Product Hunt

**Tagline:** Click anything in Windows by typing its letter

> Every button gets a letter. Type it and it's clicked. For people who live in the keyboard, or whose wrists are tired of the mouse. Free and open source.

## X

> I made a small Windows app: press Alt+. and every button gets a letter. Type it and it's clicked.
>
> Free, open source, and you can try it right in the browser 👇

## En español (X, LinkedIn, comunidades)

> Hice una app chiquita para Windows: presionás Alt+. y cada botón de la pantalla recibe una letra. La escribís y hacés clic, sin tocar el mouse.
>
> Soy estudiante, de Honduras, y es la herramienta que yo quería usar. Es gratis, el código es abierto y se puede probar en el navegador sin instalar nada. Si en algún programa te falla, contame en cuál.

## Preguntas que van a hacer

| Pregunta | Respuesta corta |
|---|---|
| Is this a keylogger? | No. The hook exists only while labels are on screen. `SECURITY.md` says where to check it, and there is no network code |
| Why isn't it signed? | Certificates cost money. SignPath signs open source for free, but asks for a project with some history. It's next |
| Why not use mousemaster / Neru / …? | They're good. This one is for people who want it to work with nothing to configure |
| Does it work in games? | Only the grid does. Games don't say what they contain |
| Why does it miss buttons in X? | It can only label what the program reports. Please open an issue |
