# OSS-Fuzz's Rust builder (nightly and cargo-fuzz), pinned by digest
FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:6f8e76ed447d22b110c981db608e20d9cd4d3a805d4276f356d28f8462314164
COPY . $SRC/pqc-binary-format
WORKDIR $SRC/pqc-binary-format
COPY .clusterfuzzlite/build.sh $SRC/
