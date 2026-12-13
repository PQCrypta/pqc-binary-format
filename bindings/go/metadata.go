package pqcbinaryformat

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
)

// The metadata section (PQC-001 section 5) as the Rust crate writes and
// reads it: a JSON object, byte values base64-encoded (standard alphabet,
// padded), keys in sorted order. The struct fields below are declared in
// that order, so MarshalMetadata writes the bytes the Rust crate writes for
// the same content.

// EncParameters are the payload AEAD's parameters (required).
type EncParameters struct {
	IV     []byte            `json:"iv"`
	Params map[string][]byte `json:"params"`
	Tag    []byte            `json:"tag"`
}

// KemParameters are a key encapsulation's public key and ciphertext.
type KemParameters struct {
	Ciphertext []byte            `json:"ciphertext"`
	Params     map[string][]byte `json:"params"`
	PublicKey  []byte            `json:"public_key"`
}

// SigParameters are a signature and the public key that verifies it.
type SigParameters struct {
	Params    map[string][]byte `json:"params"`
	PublicKey []byte            `json:"public_key"`
	Signature []byte            `json:"signature"`
}

// CompressionParameters say how the payload was compressed before it was
// encrypted.
type CompressionParameters struct {
	Algorithm    string            `json:"algorithm"`
	Level        uint8             `json:"level"`
	OriginalSize uint64            `json:"original_size"`
	Params       map[string][]byte `json:"params"`
}

// Metadata is the metadata section's content.
type Metadata struct {
	CompressionParams *CompressionParameters `json:"compression_params,omitempty"`
	Custom            map[string][]byte      `json:"custom,omitempty"`
	EncParams         EncParameters          `json:"encryption_params"`
	KemParams         *KemParameters         `json:"kem_params,omitempty"`
	SigParams         *SigParameters         `json:"signature_params,omitempty"`
}

// ErrInvalidMetadata: the metadata section is not a metadata object the
// format defines (wrapped with the reason)
var ErrInvalidMetadata = errors.New("invalid metadata")

// MarshalMetadata writes the metadata section: the canonical JSON the Rust
// crate writes for the same content, so the envelope reads in every binding.
func MarshalMetadata(m Metadata) ([]byte, error) {
	if err := m.Validate(); err != nil {
		return nil, err
	}
	// Absent byte values and maps are written as "" and {}, as the Rust
	// crate writes them, never as null
	m.EncParams = EncParameters{IV: m.EncParams.IV, Tag: orEmpty(m.EncParams.Tag), Params: mapOrEmpty(m.EncParams.Params)}
	if m.KemParams != nil {
		m.KemParams = &KemParameters{Ciphertext: orEmpty(m.KemParams.Ciphertext), PublicKey: orEmpty(m.KemParams.PublicKey), Params: mapOrEmpty(m.KemParams.Params)}
	}
	if m.SigParams != nil {
		m.SigParams = &SigParameters{PublicKey: orEmpty(m.SigParams.PublicKey), Signature: orEmpty(m.SigParams.Signature), Params: mapOrEmpty(m.SigParams.Params)}
	}
	if m.CompressionParams != nil {
		c := *m.CompressionParams
		c.Params = mapOrEmpty(c.Params)
		m.CompressionParams = &c
	}
	var out bytes.Buffer
	enc := json.NewEncoder(&out)
	// serde_json does not escape <, > and &: neither does this
	enc.SetEscapeHTML(false)
	if err := enc.Encode(m); err != nil {
		return nil, fmt.Errorf("%w: %v", ErrInvalidMetadata, err)
	}
	return bytes.TrimSuffix(out.Bytes(), []byte("\n")), nil
}

// ParseMetadata reads a metadata section: a JSON object with the required
// encryption_params (iv and tag), every byte value base64.
func ParseMetadata(section []byte) (*Metadata, error) {
	var root map[string]json.RawMessage
	if err := json.Unmarshal(section, &root); err != nil || root == nil {
		return nil, fmt.Errorf("%w: not a JSON object", ErrInvalidMetadata)
	}
	var enc map[string]json.RawMessage
	if err := json.Unmarshal(root["encryption_params"], &enc); err != nil || enc == nil {
		return nil, fmt.Errorf("%w: missing encryption_params", ErrInvalidMetadata)
	}
	for _, field := range []string{"iv", "tag"} {
		var s string
		if err := json.Unmarshal(enc[field], &s); err != nil {
			return nil, fmt.Errorf("%w: missing metadata field '%s'", ErrInvalidMetadata, field)
		}
	}
	var m Metadata
	if err := json.Unmarshal(section, &m); err != nil {
		return nil, fmt.Errorf("%w: %v", ErrInvalidMetadata, err)
	}
	if err := m.Validate(); err != nil {
		return nil, err
	}
	return &m, nil
}

// Validate checks what the format requires of the metadata: an IV.
func (m Metadata) Validate() error {
	if len(m.EncParams.IV) == 0 {
		return fmt.Errorf("%w: encryption IV cannot be empty", ErrInvalidMetadata)
	}
	return nil
}

// NewWithMetadata creates a format from its parts, the metadata written as
// the canonical section.
func NewWithMetadata(algorithmID uint16, flags byte, metadata Metadata, data []byte) (*PqcBinaryFormat, error) {
	section, err := MarshalMetadata(metadata)
	if err != nil {
		return nil, err
	}
	format := New(algorithmID, section, data)
	format.Flags = flags
	return format, nil
}

// ParsedMetadata reads the format's metadata section.
func (f *PqcBinaryFormat) ParsedMetadata() (*Metadata, error) {
	return ParseMetadata(f.Metadata)
}

func orEmpty(b []byte) []byte {
	if b == nil {
		return []byte{}
	}
	return b
}

func mapOrEmpty(m map[string][]byte) map[string][]byte {
	if m == nil {
		return map[string][]byte{}
	}
	return m
}
