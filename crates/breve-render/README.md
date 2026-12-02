# breve-render

Breve and MEI rendered as SVG, one string per page, through
[Verovio](https://www.verovio.org).

```rust
let renderer = breve_render::Renderer::new()?;
let pages = renderer.breve(text, &breve_render::Options::default())?;
```

## Verovio's licence

This crate is licensed under the Apache License 2.0. Verovio is licensed under the GNU Lesser General
Public License, version 3 (LGPL-3.0). It is not part of this crate: the crate
links it dynamically, from `libverovio.so`, so that it can be replaced without
rebuilding anything here.

- In the dev image the library is `/usr/local/lib/libverovio.so`, its resources
  (music fonts and glyph data) are in `/usr/local/share/verovio`, and its licence
  is in `/usr/local/share/doc/verovio`. It is built from the unmodified
  `version-6.4.1` source in `docker/dev.Dockerfile`.
- To use another build, put it in that place, or point `LD_LIBRARY_PATH` at the
  directory holding it; `VEROVIO_DATA` points at other resources.
- To link against a library elsewhere at build time, set `VEROVIO_LIB_DIR`.
