# DESIGN.md: Syscore (version inicial)

Reemplazable o afinable con un `DESIGN.md` de Google Stitch.

## Direccion de arte
**Corporativo tecnico, industrial de precision.** Alto contraste, cero adorno, una sola voz de color tecnico. El sitio se siente como un instrumento bien calibrado: ordenado, medido, confiable. Fotografia real de Syscore (equipos, racks, camaras, equipo en sitio), nunca ilustracion generica ni stock de oficina.

## Color (paleta oficial SYSCORE, extraida del logo)
Contencion de lujo industrial: mucho espacio negativo, lineas de 1px, esquinas rectas o de 2 a 4px, cero brillos.

| Rol | Token | Valor |
|---|---|---|
| Fondo | `--sc-bg` | #051B1E (negro petroleo) |
| Superficie | `--sc-bg-elevated` | #0A262A |
| Texto | `--sc-fg` | #F4F4F0 (blanco hueso) |
| Texto suave | `--sc-fg-muted` | #9AB0B2 |
| Linea | `--sc-border` | rgba(244, 244, 240, 0.12) |
| Neutro de estado (solo placeholders) | `--color-mute` (admin) | #7C9295 |
| **Acento (unico)** | `--sc-accent` | #8BC522 (verde lima de CORE) |

Texto sobre acento: `--sc-accent-ink` #051B1E. El motor lee `--sc-canvas`, `--sc-surface`, `--sc-ink`, `--sc-ink-soft`: son alias de los tokens de arriba en `site.css`.

**Uso del acento, con maxima contencion:** CTA principal (WhatsApp), indicador de estado activo, filete fino del logo y momento pico del scroll. Nunca fondos enteros ni bordes gruesos. Sin degradados, sin `box-shadow`, sin glow. Radios maximo 4px.

Contrastes verificados (WCAG): ver `docs/deploy.md`, seccion de auditoria.

## Tipografia (2 familias)
- Display: familia con caracter tecnico, grotesca condensada o semicondensada (candidata: Archivo Narrow / Barlow Condensed). Jamas Inter ni Roboto.
- Texto/datos: sans neutra legible (candidata: IBM Plex Sans).
- Escala con ritmo de 4px; titulares densos, interlineado ajustado; cuerpo 16 a 18px.

## Composicion
- Cuadricula visible y estricta; alineacion a izquierda como norma, centro solo por decision.
- Filetes finos (`--sc-line`) en lugar de tarjetas. Sin tarjetas anidadas.
- Datos tecnicos como tablas y especificaciones reales, sin cifras inventadas.
- Fotos reales con recorte editorial; si no hay foto, se deja el espacio con intencion.

## Movimiento (scroll-craft)
Movimiento con proposito: revelar proceso, no decorar. Todo animado desde `--sc-p`. Respeta `prefers-reduced-motion`: la composicion estatica debe leerse completa.

## Voz
Directa, tecnica, en espanol de Colombia. Un rotulo de accion unico: "Escribir por WhatsApp". Sin superlativos vacios.
