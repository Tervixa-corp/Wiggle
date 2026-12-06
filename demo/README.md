# Aeon — NOEMA Study Nº 01

A single-file, scroll-driven WebGL study. One chrome armillary (six concentric
rings and a brass core), generated in code — no models, textures or images are
loaded by the scene.

```
demo/
├── aeon.html     ← the whole site (HTML + CSS + JS)
├── aeon-og.jpg   ← social preview card (1200 × 630)
└── index.html    ← unrelated, leave alone
```

## Run it

ES modules from a CDN will not load from `file://`, so serve the folder:

```bash
cd demo
python -m http.server 8777
```

Then open <http://localhost:8777/aeon.html>. Any static server works.

## What is on the page

| Act | Element | What happens |
| --- | --- | --- |
| — | Loader | Counter → curtain lift. Fails safe after 6 s if a CDN is unreachable. |
| Hero | `Aeon` | Masked title reveal, live 3D object behind the type. |
| 01 | The Form | Six rings close from a wide armillary into a dense core. |
| 02 | Three Editions | Pinned for 320 vh; panels scrub Obsidian → Bone → Vermilion and the chrome itself re-tints. |
| 03 | Position | Manifesto, object drifts up and left. |
| 04 | Specification | The object exits the stage so the plate can be read. |
| Footer | `NOEMA` | Wordmark parallax and enquiry links. |

## Notes

- **Stack:** Three.js 0.160 (ES module), GSAP 3.12 + ScrollTrigger, Lenis 1.1.
  Fonts: Instrument Serif / Instrument Sans / IBM Plex Mono.
- **One scroll value.** A single normalized progress drives every posture through
  measured keyframes in `buildKeys()`. There are no competing property tweens.
- **Accessibility.** Skip link, visible `:focus-visible` rings, and a real
  `prefers-reduced-motion` path: no pinned 320 vh section, no split-word reveals,
  editions become a plain stack.
- **Performance.** The render loop idles once the object is off-stage; split-word
  `will-change` layers are released on completion; scroll height is cached
  instead of read every frame.
- **No WebGL / no JS.** The page degrades to full text; a `<noscript>` block
  removes the loader.

## Before deploying

`og:image` is relative (`aeon-og.jpg`). Most scrapers resolve it, but WhatsApp
and some others prefer an absolute URL — swap it for
`https://your-domain/aeon-og.jpg` once the page has a home.
