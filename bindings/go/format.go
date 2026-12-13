// Package pqcbinaryformat is a pure Go implementation of the PQC Binary
// Format, wire format version 1 (PQC-001, https://pqcrypta.com/pqcbv1/).
//
// It parses and serializes the envelope byte for byte as the Rust crate
// does, for every algorithm identifier in the registry (the Rust crate's
// tests hold this package's identifiers and names to it), and reads and
// writes authenticated envelopes (FlagAuthenticated): a KMAC256 tag under a
// shared key after the checksum.
//
// Example usage:
//
//	// Create a new format
//	format := &PqcBinaryFormat{
//		Version:     1,
//		AlgorithmID: AlgorithmHybrid,
//		Metadata:    []byte(`{"key":"value"}`),
//		Data:        encryptedData,
//	}
//	binary, err := format.Serialize()
//
//	// Parse existing format
//	format, err := Parse(binaryData)
//	fmt.Printf("Algorithm: %s\n", format.AlgorithmName())
package pqcbinaryformat

import (
	"bytes"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/binary"
	"errors"
	"fmt"
)

// Magic bytes identifying PQC Binary Format
var MagicBytes = []byte{0x50, 0x51, 0x43, 0x01} // "PQC\x01"

// Version constants
const (
	Version1 byte = 0x01
)

// Algorithm IDs - Core Algorithms
const (
	AlgorithmClassical         uint16 = 0x0050
	AlgorithmPasswordClassical uint16 = 0x0051
	AlgorithmHybrid            uint16 = 0x0100
	AlgorithmPostQuantum       uint16 = 0x0200
	AlgorithmMlKem1024         uint16 = 0x0202
	AlgorithmMultiAlgorithm    uint16 = 0x0201
)

// Algorithm IDs - Multi-KEM Series
const (
	AlgorithmMultiKem       uint16 = 0x0203
	AlgorithmMultiKemTriple uint16 = 0x0204
	AlgorithmQuadLayer      uint16 = 0x0205
)

// Algorithm IDs - Advanced Stacks
const (
	AlgorithmLatticeCodeHybrid uint16 = 0x0206
	AlgorithmPq3Stack          uint16 = 0x0207
)

// Algorithm IDs - KEMs the PQCrypta platform assigns in the post-quantum range
const (
	AlgorithmX25519MlKem768  uint16 = 0x0208 // X-Wing: ML-KEM-768 + X25519
	AlgorithmFrodoKem1344    uint16 = 0x0209
	AlgorithmClassicMcEliece uint16 = 0x020A
	AlgorithmFrodoKem976     uint16 = 0x020B
)

// Algorithm IDs - Max Secure Series
const (
	AlgorithmMaxSecureLightweight      uint16 = 0x0300
	AlgorithmMaxSecurePurePQ           uint16 = 0x0301
	AlgorithmMaxSecureHybrid           uint16 = 0x0302
	AlgorithmMaxSecureStateless        uint16 = 0x0303
	AlgorithmMaxSecureCryptoAgile      uint16 = 0x0304
	AlgorithmMaxSecurePQCZK            uint16 = 0x0305
	AlgorithmMaxSecureHybridTransition uint16 = 0x0306
)

// Algorithm IDs - FN-DSA Signature Series
const (
	AlgorithmFnDsa512Compact      uint16 = 0x0400
	AlgorithmFnDsa1024Security    uint16 = 0x0401
	AlgorithmFnDsaFPHardened      uint16 = 0x0402
	AlgorithmFnDsaDualSignature   uint16 = 0x0403
	AlgorithmFnDsaTransition      uint16 = 0x0404
	AlgorithmFnDsaZK              uint16 = 0x0405
	AlgorithmFnDsaZKStack         uint16 = 0x0406
	AlgorithmFnDsaTransitionStack uint16 = 0x0407
)

// Algorithm IDs - Experimental Series
const (
	AlgorithmQuantumLatticeFusion      uint16 = 0x0500
	AlgorithmPostZKHomomorphic         uint16 = 0x0501
	AlgorithmQuantumResistantConsensus uint16 = 0x0502
	AlgorithmEntropyOrchestrated       uint16 = 0x0503
	AlgorithmLatticeCodeHybridFn       uint16 = 0x0504
	AlgorithmAISynthesizedCryptoAgile  uint16 = 0x0505
	AlgorithmExperimental              uint16 = 0x0506
)

// Algorithm IDs - HQC Code-Based Series (NIST 2025 Backup KEM)
const (
	AlgorithmHqc128 uint16 = 0x0600
	AlgorithmHqc192 uint16 = 0x0601
	AlgorithmHqc256 uint16 = 0x0602
)

// Algorithm IDs - NIST ML-KEM Variants (FIPS 203)
const (
	AlgorithmMlKem512 uint16 = 0x0700
	AlgorithmMlKem768 uint16 = 0x0701
)

// Algorithm IDs - NIST ML-DSA Variants (FIPS 204)
const (
	AlgorithmMlDsa44 uint16 = 0x0800
	AlgorithmMlDsa65 uint16 = 0x0801
	AlgorithmMlDsa87 uint16 = 0x0802
)

// Algorithm IDs - NIST SLH-DSA Variants (FIPS 205)
const (
	AlgorithmSlhDsaSha2_128s uint16 = 0x0900
	AlgorithmSlhDsaSha2_128f uint16 = 0x0901
	AlgorithmSlhDsaSha2_192s uint16 = 0x0902
	AlgorithmSlhDsaSha2_192f uint16 = 0x0903
	AlgorithmSlhDsaSha2_256s uint16 = 0x0904
	AlgorithmSlhDsaSha2_256f uint16 = 0x0905
)

// Algorithm name mappings
var algorithmNames = map[uint16]string{
	AlgorithmClassical:                 "Classical",
	AlgorithmPasswordClassical:         "Password Classical",
	AlgorithmHybrid:                    "Hybrid",
	AlgorithmPostQuantum:               "Post-Quantum",
	AlgorithmMlKem1024:                 "ML-KEM-1024",
	AlgorithmMultiAlgorithm:            "Multi-Algorithm",
	AlgorithmMultiKem:                  "Multi-KEM Dual Layer",
	AlgorithmMultiKemTriple:            "Multi-KEM Triple Layer",
	AlgorithmQuadLayer:                 "Quad-Layer",
	AlgorithmLatticeCodeHybrid:         "Lattice-Code Hybrid",
	AlgorithmPq3Stack:                  "PQ3-Stack",
	AlgorithmX25519MlKem768:            "X25519MLKEM768",
	AlgorithmFrodoKem1344:              "FrodoKEM-1344",
	AlgorithmClassicMcEliece:           "Classic-McEliece-6960119",
	AlgorithmFrodoKem976:               "FrodoKEM-976",
	AlgorithmMaxSecureLightweight:      "Max Secure: PQ Lightweight",
	AlgorithmMaxSecurePurePQ:           "Max Secure: Pure PQ",
	AlgorithmMaxSecureHybrid:           "Max Secure: Hybrid",
	AlgorithmMaxSecureStateless:        "Max Secure: Stateless",
	AlgorithmMaxSecureCryptoAgile:      "Max Secure: Crypto-Agile",
	AlgorithmMaxSecurePQCZK:            "Max Secure: PQC + ZK",
	AlgorithmMaxSecureHybridTransition: "Max Secure: Hybrid Transition",
	AlgorithmFnDsa512Compact:           "FN-DSA 512: Compact",
	AlgorithmFnDsa1024Security:         "FN-DSA 1024: High-Security",
	AlgorithmFnDsaFPHardened:           "FN-DSA: Floating-Point Hardened",
	AlgorithmFnDsaDualSignature:        "FN-DSA: Dual Signature",
	AlgorithmFnDsaTransition:           "FN-DSA: Transition Stack",
	AlgorithmFnDsaZK:                   "FN-DSA + ZK Stack",
	AlgorithmFnDsaZKStack:              "FN-DSA + ZK Stack Enhanced",
	AlgorithmFnDsaTransitionStack:      "FN-DSA: Transition Stack Enhanced",
	AlgorithmQuantumLatticeFusion:      "Quantum-Inspired Lattice Fusion",
	AlgorithmPostZKHomomorphic:         "Post-ZK Homomorphic",
	AlgorithmQuantumResistantConsensus: "Quantum-Resistant Consensus",
	AlgorithmEntropyOrchestrated:       "Entropy-Orchestrated",
	AlgorithmLatticeCodeHybridFn:       "Lattice-Code Hybrid FN",
	AlgorithmAISynthesizedCryptoAgile:  "AI-Synthesized Crypto-Agile",
	AlgorithmExperimental:              "Experimental Engine",
	AlgorithmHqc128:                    "HQC-128",
	AlgorithmHqc192:                    "HQC-192",
	AlgorithmHqc256:                    "HQC-256",
	AlgorithmMlKem512:                  "ML-KEM-512",
	AlgorithmMlKem768:                  "ML-KEM-768",
	AlgorithmMlDsa44:                   "ML-DSA-44",
	AlgorithmMlDsa65:                   "ML-DSA-65",
	AlgorithmMlDsa87:                   "ML-DSA-87",
	AlgorithmSlhDsaSha2_128s:           "SLH-DSA-SHA2-128s",
	AlgorithmSlhDsaSha2_128f:           "SLH-DSA-SHA2-128f",
	AlgorithmSlhDsaSha2_192s:           "SLH-DSA-SHA2-192s",
	AlgorithmSlhDsaSha2_192f:           "SLH-DSA-SHA2-192f",
	AlgorithmSlhDsaSha2_256s:           "SLH-DSA-SHA2-256s",
	AlgorithmSlhDsaSha2_256f:           "SLH-DSA-SHA2-256f",
}

// Feature flags (PQC-001 section 3.2.4). The four high bits are reserved:
// an envelope that sets one is refused.
const (
	// FlagCompression: the payload was compressed before it was encrypted
	FlagCompression byte = 0x01
	// FlagStreaming: the payload is one part of a stream
	FlagStreaming byte = 0x02
	// FlagAuthenticated: a KMAC256 tag under a shared key follows the
	// checksum; written with SerializeAuthenticated, read with
	// ParseAuthenticated
	FlagAuthenticated byte = 0x04
	// FlagExperimental: the envelope uses an experimental feature
	FlagExperimental byte = 0x08

	definedFlags byte = 0x0F
)

const (
	// AuthTagSize is the size in bytes of an authenticated envelope's tag
	AuthTagSize = 32
	// AuthKeyMinSize is the shortest key an authenticated envelope is
	// written or read with: KMAC256's 256-bit security strength
	AuthKeyMinSize = 32

	checksumSize = 32
	// The bytes before the metadata: magic, version, algorithm, flags, length
	headerSize = 12
)

// authCustomization is KMAC256's customization string S for the tag (SP
// 800-185 section 4.2).
var authCustomization = []byte("PQC binary format v1 authentication tag")

// Errors
var (
	ErrInvalidMagic    = errors.New("invalid magic bytes")
	ErrInvalidVersion  = errors.New("invalid version")
	ErrInvalidChecksum = errors.New("invalid checksum")
	ErrInvalidLength   = errors.New("invalid data length")
	ErrBufferTooSmall  = errors.New("buffer too small")
	// ErrUnknownAlgorithm: the identifier is not in the registry
	ErrUnknownAlgorithm = errors.New("unknown algorithm identifier")
	// ErrReservedFlags: a reserved flag bit (0x10 to 0x80) is set
	ErrReservedFlags = errors.New("reserved flag bits set")
	// ErrAuthenticationKeyRequired: the envelope sets FlagAuthenticated, so
	// it is written and read with a key
	ErrAuthenticationKeyRequired = errors.New("the envelope is authenticated (flag 0x04): write and read it with a key")
	// ErrNotAuthenticated: a keyed reader or writer was given an envelope
	// without FlagAuthenticated, which carries no tag
	ErrNotAuthenticated = errors.New("the envelope is not authenticated (flag 0x04 clear): it carries no tag")
	// ErrAuthenticationFailed: the tag is not the key's for these bytes
	ErrAuthenticationFailed = errors.New("authentication tag verification failed")
	// ErrShortKey: an authentication key is shorter than AuthKeyMinSize
	ErrShortKey = errors.New("an authentication key is at least 32 bytes")
)

// PqcBinaryFormat represents a PQC Binary Format structure
type PqcBinaryFormat struct {
	// Magic bytes (always "PQC\x01")
	Magic []byte

	// Version (currently 0x01)
	Version byte

	// Algorithm identifier (16-bit)
	AlgorithmID uint16

	// Feature flags (FlagCompression, FlagStreaming, FlagAuthenticated,
	// FlagExperimental); the high four bits are reserved
	Flags byte

	// Metadata length (32-bit)
	MetadataLen uint32

	// Data length (64-bit)
	DataLen uint64

	// Algorithm-specific metadata
	Metadata []byte

	// Encrypted payload
	Data []byte

	// SHA-256 checksum (32 bytes)
	Checksum [32]byte
}

// New creates a new PqcBinaryFormat with the given parameters
func New(algorithmID uint16, metadata, data []byte) *PqcBinaryFormat {
	format := &PqcBinaryFormat{
		Magic:       make([]byte, 4),
		Version:     Version1,
		AlgorithmID: algorithmID,
		Flags:       0,
		MetadataLen: uint32(len(metadata)),
		DataLen:     uint64(len(data)),
		Metadata:    metadata,
		Data:        data,
	}
	copy(format.Magic, MagicBytes)
	return format
}

// Parse parses a PQC Binary Format from bytes, verifying its checksum. An
// authenticated envelope (FlagAuthenticated) is refused: it is read with
// ParseAuthenticated.
func Parse(data []byte) (*PqcBinaryFormat, error) {
	return parse(data, nil)
}

// ParseAuthenticated parses an authenticated envelope, checking its
// checksum and then its KMAC256 tag under key before anything of it is
// returned. A reader that requires authentication calls this, never Parse:
// an envelope whose flag was cleared, its tag dropped and its checksum
// recomputed is refused here (ErrNotAuthenticated), though Parse reads it.
func ParseAuthenticated(data, key []byte) (*PqcBinaryFormat, error) {
	if len(key) < AuthKeyMinSize {
		return nil, ErrShortKey
	}
	return parse(data, key)
}

// parse is both readers: the fixed fields, the lengths (each checked against
// the bytes there before it is used as an index), the checksum, and the tag
// where a key is given.
func parse(data, key []byte) (*PqcBinaryFormat, error) {
	keyed := key != nil
	trailer := checksumSize
	if keyed {
		trailer += AuthTagSize
	}
	// The smallest envelope: header, empty metadata, data length, empty
	// data, trailer (52 bytes, or 84 authenticated)
	if len(data) < headerSize+8+trailer {
		return nil, ErrBufferTooSmall
	}
	if !bytes.Equal(data[:4], MagicBytes) {
		return nil, ErrInvalidMagic
	}
	if data[4] != Version1 {
		return nil, ErrInvalidVersion
	}
	algorithmID := binary.LittleEndian.Uint16(data[5:7])
	if _, ok := algorithmNames[algorithmID]; !ok {
		return nil, ErrUnknownAlgorithm
	}
	flags := data[7]
	if flags&^definedFlags != 0 {
		return nil, ErrReservedFlags
	}
	authenticated := flags&FlagAuthenticated != 0
	if authenticated && !keyed {
		return nil, ErrAuthenticationKeyRequired
	}
	if !authenticated && keyed {
		return nil, ErrNotAuthenticated
	}

	// What the metadata and the data share
	rest := uint64(len(data) - headerSize - 8 - trailer)
	metadataLen := binary.LittleEndian.Uint32(data[8:12])
	if uint64(metadataLen) > rest {
		return nil, ErrInvalidLength
	}
	metaEnd := headerSize + int(metadataLen)
	dataLen := binary.LittleEndian.Uint64(data[metaEnd : metaEnd+8])
	if dataLen != rest-uint64(metadataLen) {
		return nil, ErrInvalidLength
	}
	dataStart := metaEnd + 8
	dataEnd := dataStart + int(dataLen)
	checksumEnd := dataEnd + checksumSize

	// The checksum, then the tag, over the bytes as they arrived, compared
	// in constant time
	sum := sha256.Sum256(data[:dataEnd])
	if subtle.ConstantTimeCompare(sum[:], data[dataEnd:checksumEnd]) != 1 {
		return nil, ErrInvalidChecksum
	}
	if keyed {
		tag := kmac256(key, data[:checksumEnd], AuthTagSize, authCustomization)
		if subtle.ConstantTimeCompare(tag, data[checksumEnd:]) != 1 {
			return nil, ErrAuthenticationFailed
		}
	}
	// The metadata, once the bytes are verified: what every binding reads
	if _, err := ParseMetadata(data[headerSize:metaEnd]); err != nil {
		return nil, err
	}

	format := &PqcBinaryFormat{
		Magic:       data[0:4],
		Version:     data[4],
		AlgorithmID: algorithmID,
		Flags:       flags,
		MetadataLen: metadataLen,
		DataLen:     dataLen,
	}
	if metadataLen > 0 {
		format.Metadata = data[headerSize:metaEnd]
	}
	if dataLen > 0 {
		format.Data = data[dataStart:dataEnd]
	}
	copy(format.Checksum[:], data[dataEnd:checksumEnd])
	return format, nil
}

// Serialize serializes the format to bytes with its checksum. An
// authenticated envelope (FlagAuthenticated) is refused: it is written with
// SerializeAuthenticated.
func (f *PqcBinaryFormat) Serialize() ([]byte, error) {
	if f.Flags&FlagAuthenticated != 0 {
		return nil, ErrAuthenticationKeyRequired
	}
	return f.serialize()
}

// SerializeAuthenticated serializes an authenticated envelope
// (FlagAuthenticated): the layout Serialize writes, then a 32-byte tag,
// KMAC256(key, every byte before the tag, 256 bits, "PQC binary format v1
// authentication tag"). Unlike the checksum, which anyone can recompute
// after changing a byte, the tag can be made only with the key.
func (f *PqcBinaryFormat) SerializeAuthenticated(key []byte) ([]byte, error) {
	if f.Flags&FlagAuthenticated == 0 {
		return nil, ErrNotAuthenticated
	}
	if len(key) < AuthKeyMinSize {
		return nil, ErrShortKey
	}
	buf, err := f.serialize()
	if err != nil {
		return nil, err
	}
	return append(buf, kmac256(key, buf, AuthTagSize, authCustomization)...), nil
}

// serialize writes the layout of PQC-001 section 3.1, the checksum last.
func (f *PqcBinaryFormat) serialize() ([]byte, error) {
	if f.Version != Version1 {
		return nil, ErrInvalidVersion
	}
	if _, ok := algorithmNames[f.AlgorithmID]; !ok {
		return nil, ErrUnknownAlgorithm
	}
	if f.Flags&^definedFlags != 0 {
		return nil, ErrReservedFlags
	}
	// The metadata as every binding reads it (MarshalMetadata writes it so)
	if _, err := ParseMetadata(f.Metadata); err != nil {
		return nil, err
	}
	buf := make([]byte, 0, headerSize+len(f.Metadata)+8+len(f.Data)+checksumSize+AuthTagSize)
	buf = append(buf, MagicBytes...)
	buf = append(buf, f.Version)
	buf = binary.LittleEndian.AppendUint16(buf, f.AlgorithmID)
	buf = append(buf, f.Flags)
	buf = binary.LittleEndian.AppendUint32(buf, uint32(len(f.Metadata)))
	buf = append(buf, f.Metadata...)
	buf = binary.LittleEndian.AppendUint64(buf, uint64(len(f.Data)))
	buf = append(buf, f.Data...)
	f.Checksum = sha256.Sum256(buf)
	return append(buf, f.Checksum[:]...), nil
}

// VerifyChecksum verifies the SHA-256 checksum, in constant time. It detects
// accidental damage: anyone who changes a byte can recompute it, which is
// what an authenticated envelope's tag is for.
func (f *PqcBinaryFormat) VerifyChecksum() bool {
	// Reconstruct the data that was checksummed
	buf := new(bytes.Buffer)

	// Write all fields except checksum, in spec order (little-endian)
	buf.Write(f.Magic)
	buf.WriteByte(f.Version)

	algID := make([]byte, 2)
	binary.LittleEndian.PutUint16(algID, f.AlgorithmID)
	buf.Write(algID)

	buf.WriteByte(f.Flags)

	metaLen := make([]byte, 4)
	binary.LittleEndian.PutUint32(metaLen, uint32(len(f.Metadata)))
	buf.Write(metaLen)

	buf.Write(f.Metadata)

	dataLen := make([]byte, 8)
	binary.LittleEndian.PutUint64(dataLen, uint64(len(f.Data)))
	buf.Write(dataLen)

	buf.Write(f.Data)

	calculated := sha256.Sum256(buf.Bytes())
	return subtle.ConstantTimeCompare(calculated[:], f.Checksum[:]) == 1
}

// AssociatedData is what a writer gives its AEAD (AES-256-GCM,
// ChaCha20-Poly1305) as associated data when it encrypts the payload: the
// envelope's first eight bytes, magic || version || algorithm ID (LE) ||
// flags, known before the ciphertext is. Bound so, the payload decrypts only
// under the header it was written with: a swapped algorithm identifier, or a
// cleared authentication flag with its tag dropped, fails the AEAD's own tag
// check though the checksum was recomputed.
func AssociatedData(algorithmID uint16, flags byte) [8]byte {
	var aad [8]byte
	copy(aad[:4], MagicBytes)
	aad[4] = Version1
	binary.LittleEndian.PutUint16(aad[5:7], algorithmID)
	aad[7] = flags
	return aad
}

// HeaderAssociatedData is this envelope's AssociatedData: what a reader
// gives its AEAD when it decrypts the payload.
func (f *PqcBinaryFormat) HeaderAssociatedData() [8]byte {
	return AssociatedData(f.AlgorithmID, f.Flags)
}

// AlgorithmName returns the human-readable algorithm name
func (f *PqcBinaryFormat) AlgorithmName() string {
	if name, ok := algorithmNames[f.AlgorithmID]; ok {
		return name
	}
	return fmt.Sprintf("Unknown-0x%04X", f.AlgorithmID)
}

// IsQuantumResistant returns true if the algorithm is quantum-resistant
func (f *PqcBinaryFormat) IsQuantumResistant() bool {
	// Classical algorithms are not quantum-resistant
	if f.AlgorithmID == AlgorithmClassical || f.AlgorithmID == AlgorithmPasswordClassical {
		return false
	}
	// All other algorithms in the spec are quantum-resistant or hybrid
	return true
}

// Size returns the total size of the serialized format in bytes, with the
// tag for an authenticated envelope
func (f *PqcBinaryFormat) Size() int {
	size := headerSize + len(f.Metadata) + 8 + len(f.Data) + checksumSize
	if f.Flags&FlagAuthenticated != 0 {
		size += AuthTagSize
	}
	return size
}

// String returns a string representation of the format
func (f *PqcBinaryFormat) String() string {
	return fmt.Sprintf("PqcBinaryFormat{Version: %d, Algorithm: %s (0x%04X), MetadataLen: %d, DataLen: %d}",
		f.Version, f.AlgorithmName(), f.AlgorithmID, len(f.Metadata), len(f.Data))
}
