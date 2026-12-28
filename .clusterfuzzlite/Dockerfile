# OSS-Fuzz's Rust builder (nightly and cargo-fuzz), pinned by digest
FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:d00c92d66544aff1f020219c68ea9c5fabfd1dce786b4a7fefe1a3672d14ebff
COPY . $SRC/pqc-binary-format
WORKDIR $SRC/pqc-binary-format
COPY .clusterfuzzlite/build.sh $SRC/
