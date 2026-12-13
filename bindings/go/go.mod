// Major version 2 and up carry it in the path (Go semantic import
// versioning): a v2 tag of a path without /v2 is ignored by the module proxy.
module github.com/PQCrypta/pqc-binary-format/bindings/go/v4

// crypto/sha3 (cSHAKE256, for KMAC256) is in the standard library from 1.24
go 1.24

// Pure Go implementation - no external dependencies required
// This module provides a fully portable PQC Binary Format implementation
