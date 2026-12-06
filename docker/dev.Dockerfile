# Verovio, built as a shared library (story 040). Only the library, its
# resources and its licence reach the dev image; the C++ toolchain stays here.
FROM rust:1.100.0-slim AS verovio

ARG VEROVIO_VERSION=6.4.1
ARG VEROVIO_SHA256=401e555ab19825d6843f662c8d4e40a310f0f63f349461d24b685d6e32209fbc

RUN apt-get update \
 && apt-get install -y --no-install-recommends cmake g++ make curl ca-certificates \
 && rm -rf /var/lib/apt/lists/*

RUN curl -fsSL -o /tmp/verovio.tar.gz \
      "https://github.com/rism-digital/verovio/archive/refs/tags/version-${VEROVIO_VERSION}.tar.gz" \
 && echo "${VEROVIO_SHA256}  /tmp/verovio.tar.gz" | sha256sum -c - \
 && mkdir /src && tar xzf /tmp/verovio.tar.gz -C /src --strip-components=1

# Breve only ever feeds Verovio MEI, so the other input formats are left out,
# except MusicXML: 6.4.1 does not build without it. `-ffp-contract=off` keeps
# arm64 from fusing multiply-adds, so the SVG snapshots match on every CPU.
RUN mkdir /src/build && cd /src/build \
 && cmake ../cmake -DCMAKE_BUILD_TYPE=Release -DBUILD_AS_LIBRARY=ON \
      -DCMAKE_CXX_FLAGS=-ffp-contract=off \
      -DNO_HUMDRUM_SUPPORT=ON -DNO_PAE_SUPPORT=ON -DNO_ABC_SUPPORT=ON \
      -DNO_GABC_SUPPORT=ON \
 && make -j"$(nproc)" verovio \
 && mkdir -p /out/lib /out/share/verovio /out/share/doc/verovio \
 && cp libverovio.so /out/lib/ \
 && cp -r /src/data/. /out/share/verovio/ \
 && cp /src/COPYING /src/COPYING.LESSER /out/share/doc/verovio/

FROM rust:1.100.0-slim

# FluidSynth and the MuseScore General SoundFont (MIT) render MIDI to audio,
# and SoX draws its spectrogram (`midi-audio`, story 030). rsvg-convert and
# pdftoppm turn rendered SVG and PDF into PNG for review (`render-review`).
RUN apt-get update \
 && apt-get install -y --no-install-recommends nodejs binaryen libxml2-utils \
      fluidsynth musescore-general-soundfont sox librsvg2-bin poppler-utils \
      fonts-dejavu-core git \
 && rm -rf /var/lib/apt/lists/*

COPY --from=verovio /out/lib/libverovio.so /usr/local/lib/
COPY --from=verovio /out/share/verovio /usr/local/share/verovio
COPY --from=verovio /out/share/doc/verovio /usr/local/share/doc/verovio
RUN ldconfig

COPY rust-toolchain.toml /tmp/toolchain/
RUN cd /tmp/toolchain && rustup toolchain install && rustc --version && rm -rf /tmp/toolchain

# crates.io 0.2.0 exits 0 when a script fails; the unreleased fix is pinned by commit.
# cargo-llvm-cov measures test coverage (`coverage`), with rustup's llvm-tools.
# cargo-sweep keeps the target volume under a size, oldest output first (`sweep`).
RUN cargo install --git https://github.com/JoshMcguigan/cargo-run-script \
      --rev 96df2827f98882cd5df2fb2155b8dc4ada384c27 --locked \
 && cargo install wasm-pack --version 0.15.1 --locked \
 && cargo install wasm-bindgen-cli --version 0.2.130 --locked \
 && cargo install cargo-llvm-cov --version 0.6.16 --locked \
 && cargo install cargo-sweep --version 0.8.0 --locked \
 && rm -rf /usr/local/cargo/registry /usr/local/cargo/git

WORKDIR /work
