# OSS-Fuzz's Rust builder (nightly and cargo-fuzz), pinned by digest
FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:51f55e3806c7f4d44e012d9bf054662428f58e68cfbf83c8d819cdef57fe08bd
COPY . $SRC/pqc-binary-format
WORKDIR $SRC/pqc-binary-format
COPY .clusterfuzzlite/build.sh $SRC/
