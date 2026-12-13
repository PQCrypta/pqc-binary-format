package pqcbinaryformat

import (
	"bytes"
	"crypto/sha256"
	"encoding/binary"
	"testing"
)

// section is a metadata section every binding reads: an IV and tag, and
// what the case adds
func section(t testing.TB, m Metadata) []byte {
	t.Helper()
	if m.EncParams.IV == nil {
		m.EncParams.IV = bytes.Repeat([]byte{1}, 12)
		m.EncParams.Tag = bytes.Repeat([]byte{2}, 16)
	}
	out, err := MarshalMetadata(m)
	if err != nil {
		t.Fatal(err)
	}
	return out
}

func TestNew(t *testing.T) {
	metadata := []byte(`{"key":"value"}`)
	data := []byte("encrypted data here")

	format := New(AlgorithmHybrid, metadata, data)

	if !bytes.Equal(format.Magic, MagicBytes) {
		t.Errorf("Magic bytes mismatch: got %v, want %v", format.Magic, MagicBytes)
	}

	if format.Version != Version1 {
		t.Errorf("Version mismatch: got %d, want %d", format.Version, Version1)
	}

	if format.AlgorithmID != AlgorithmHybrid {
		t.Errorf("AlgorithmID mismatch: got 0x%04X, want 0x%04X", format.AlgorithmID, AlgorithmHybrid)
	}

	if !bytes.Equal(format.Metadata, metadata) {
		t.Errorf("Metadata mismatch")
	}

	if !bytes.Equal(format.Data, data) {
		t.Errorf("Data mismatch")
	}
}

func TestSerializeAndParse(t *testing.T) {
	tests := []struct {
		name        string
		algorithmID uint16
		metadata    []byte
		data        []byte
	}{
		{
			name:        "Classical algorithm",
			algorithmID: AlgorithmClassical,
			metadata:    section(t, Metadata{Custom: map[string][]byte{"encryption": []byte("AES-256-GCM")}}),
			data:        []byte("test encrypted data"),
		},
		{
			name:        "Hybrid algorithm",
			algorithmID: AlgorithmHybrid,
			metadata: section(t, Metadata{
				KemParams: &KemParameters{PublicKey: []byte{3, 4}, Ciphertext: []byte{5, 6}},
				SigParams: &SigParameters{PublicKey: []byte{7}, Signature: []byte{8, 9}},
			}),
			data: []byte("quantum-resistant encrypted data"),
		},
		{
			name:        "Minimal metadata",
			algorithmID: AlgorithmPostQuantum,
			metadata:    section(t, Metadata{}),
			data:        []byte("data with only an IV and tag"),
		},
		{
			name:        "Large data",
			algorithmID: AlgorithmMlKem1024,
			metadata: section(t, Metadata{CompressionParams: &CompressionParameters{
				Algorithm: "zstd", Level: 3, OriginalSize: 20000,
			}}),
			data: make([]byte, 10000),
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			// Create format
			original := New(tt.algorithmID, tt.metadata, tt.data)

			// Serialize
			serialized, err := original.Serialize()
			if err != nil {
				t.Fatalf("Serialize failed: %v", err)
			}

			// Parse
			parsed, err := Parse(serialized)
			if err != nil {
				t.Fatalf("Parse failed: %v", err)
			}

			// Compare
			if !bytes.Equal(parsed.Magic, original.Magic) {
				t.Errorf("Magic mismatch")
			}

			if parsed.Version != original.Version {
				t.Errorf("Version mismatch")
			}

			if parsed.AlgorithmID != original.AlgorithmID {
				t.Errorf("AlgorithmID mismatch: got 0x%04X, want 0x%04X", parsed.AlgorithmID, original.AlgorithmID)
			}

			if !bytes.Equal(parsed.Metadata, original.Metadata) {
				t.Errorf("Metadata mismatch")
			}

			if !bytes.Equal(parsed.Data, original.Data) {
				t.Errorf("Data mismatch")
			}

			if parsed.Checksum != original.Checksum {
				t.Errorf("Checksum mismatch")
			}
		})
	}
}

func TestParseInvalidMagic(t *testing.T) {
	data := make([]byte, 100)
	copy(data, []byte{0x00, 0x00, 0x00, 0x00}) // Invalid magic

	_, err := Parse(data)
	if err != ErrInvalidMagic {
		t.Errorf("Expected ErrInvalidMagic, got %v", err)
	}
}

func TestParseInvalidVersion(t *testing.T) {
	data := make([]byte, 100)
	copy(data, MagicBytes)
	data[4] = 0xFF // Invalid version

	_, err := Parse(data)
	if err != ErrInvalidVersion {
		t.Errorf("Expected ErrInvalidVersion, got %v", err)
	}
}

func TestParseBufferTooSmall(t *testing.T) {
	data := make([]byte, 10) // Too small

	_, err := Parse(data)
	if err != ErrBufferTooSmall {
		t.Errorf("Expected ErrBufferTooSmall, got %v", err)
	}
}

func TestParseInvalidChecksum(t *testing.T) {
	// Create valid format
	format := New(AlgorithmHybrid, section(t, Metadata{}), []byte("data"))
	serialized, err := format.Serialize()
	if err != nil {
		t.Fatal(err)
	}

	// Corrupt checksum
	serialized[len(serialized)-1] ^= 0xFF

	_, err = Parse(serialized)
	if err != ErrInvalidChecksum {
		t.Errorf("Expected ErrInvalidChecksum, got %v", err)
	}
}

func TestVerifyChecksum(t *testing.T) {
	format := New(AlgorithmPostQuantum, []byte("test metadata"), []byte("test data"))

	// Calculate correct checksum (spec order, little-endian)
	buf := new(bytes.Buffer)
	buf.Write(format.Magic)
	buf.WriteByte(format.Version)

	algID := make([]byte, 2)
	binary.LittleEndian.PutUint16(algID, format.AlgorithmID)
	buf.Write(algID)

	buf.WriteByte(format.Flags)

	metaLen := make([]byte, 4)
	binary.LittleEndian.PutUint32(metaLen, uint32(len(format.Metadata)))
	buf.Write(metaLen)

	buf.Write(format.Metadata)

	dataLen := make([]byte, 8)
	binary.LittleEndian.PutUint64(dataLen, uint64(len(format.Data)))
	buf.Write(dataLen)

	buf.Write(format.Data)

	format.Checksum = sha256.Sum256(buf.Bytes())

	if !format.VerifyChecksum() {
		t.Error("Valid checksum failed verification")
	}

	// Corrupt checksum
	format.Checksum[0] ^= 0xFF

	if format.VerifyChecksum() {
		t.Error("Invalid checksum passed verification")
	}
}

func TestAlgorithmName(t *testing.T) {
	tests := []struct {
		algorithmID uint16
		expected    string
	}{
		{AlgorithmClassical, "Classical"},
		{AlgorithmHybrid, "Hybrid"},
		{AlgorithmPostQuantum, "Post-Quantum"},
		{AlgorithmMlKem1024, "ML-KEM-1024"},
		{AlgorithmMultiKem, "Multi-KEM Dual Layer"},
		{AlgorithmQuadLayer, "Quad-Layer"},
		{AlgorithmMaxSecurePurePQ, "Max Secure: Pure PQ"},
		{AlgorithmFnDsa1024Security, "FN-DSA 1024: High-Security"},
		{AlgorithmQuantumLatticeFusion, "Quantum-Inspired Lattice Fusion"},
		{0x9999, "Unknown-0x9999"},
	}

	for _, tt := range tests {
		format := New(tt.algorithmID, nil, nil)
		got := format.AlgorithmName()
		if got != tt.expected {
			t.Errorf("AlgorithmName(0x%04X) = %s, want %s", tt.algorithmID, got, tt.expected)
		}
	}
}

func TestIsQuantumResistant(t *testing.T) {
	tests := []struct {
		algorithmID uint16
		expected    bool
	}{
		{AlgorithmClassical, false},
		{AlgorithmPasswordClassical, false},
		{AlgorithmHybrid, true},
		{AlgorithmPostQuantum, true},
		{AlgorithmMlKem1024, true},
		{AlgorithmMultiKem, true},
		{AlgorithmMaxSecurePurePQ, true},
	}

	for _, tt := range tests {
		format := New(tt.algorithmID, nil, nil)
		got := format.IsQuantumResistant()
		if got != tt.expected {
			t.Errorf("IsQuantumResistant(0x%04X) = %v, want %v", tt.algorithmID, got, tt.expected)
		}
	}
}

func TestSize(t *testing.T) {
	tests := []struct {
		name         string
		metadataLen  int
		dataLen      int
		expectedSize int
	}{
		{"Empty", 0, 0, 52},
		{"With metadata", 100, 0, 152},
		{"With data", 0, 500, 552},
		{"With both", 100, 500, 652},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			metadata := make([]byte, tt.metadataLen)
			data := make([]byte, tt.dataLen)
			format := New(AlgorithmHybrid, metadata, data)

			if format.Size() != tt.expectedSize {
				t.Errorf("Size() = %d, want %d", format.Size(), tt.expectedSize)
			}
		})
	}
}

func TestString(t *testing.T) {
	format := New(AlgorithmHybrid, []byte("metadata"), []byte("data"))
	str := format.String()

	expected := "PqcBinaryFormat{Version: 1, Algorithm: Hybrid (0x0100), MetadataLen: 8, DataLen: 4}"
	if str != expected {
		t.Errorf("String() = %s, want %s", str, expected)
	}
}

func BenchmarkSerialize(b *testing.B) {
	metadata := section(b, Metadata{Custom: map[string][]byte{"algorithm": []byte("hybrid")}})
	data := make([]byte, 1024)
	format := New(AlgorithmHybrid, metadata, data)

	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		_, _ = format.Serialize()
	}
}

func BenchmarkParse(b *testing.B) {
	metadata := section(b, Metadata{Custom: map[string][]byte{"algorithm": []byte("hybrid")}})
	data := make([]byte, 1024)
	format := New(AlgorithmHybrid, metadata, data)
	serialized, _ := format.Serialize()

	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		_, _ = Parse(serialized)
	}
}

func BenchmarkVerifyChecksum(b *testing.B) {
	format := New(AlgorithmHybrid, section(b, Metadata{}), make([]byte, 1024))
	format.Serialize()

	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		format.VerifyChecksum()
	}
}

// The section MarshalMetadata writes is the Rust crate's canonical JSON:
// sorted keys, base64 byte values, empty maps as {}, never null
func TestMetadataIsTheCanonicalSection(t *testing.T) {
	got := string(section(t, Metadata{Custom: map[string][]byte{"b": {1}, "a": {2}}}))
	want := `{"custom":{"a":"Ag==","b":"AQ=="},"encryption_params":{"iv":"AQEBAQEBAQEBAQEB","params":{},"tag":"AgICAgICAgICAgICAgICAg=="}}`
	if got != want {
		t.Fatalf("section\n got %s\nwant %s", got, want)
	}
	parsed, err := ParseMetadata([]byte(got))
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(parsed.Custom["a"], []byte{2}) || len(parsed.EncParams.Tag) != 16 {
		t.Errorf("read back %+v", parsed)
	}
	for _, bad := range []string{``, `[]`, `{}`, `{"encryption_params":{"iv":"AQ=="}}`, `{"encryption_params":{"iv":"","tag":""}}`, `{"encryption_params":{"iv":"!","tag":""}}`} {
		if _, err := ParseMetadata([]byte(bad)); err == nil {
			t.Errorf("%q accepted", bad)
		}
	}
	// An envelope whose metadata is not a section is neither written nor read
	if _, err := New(AlgorithmHybrid, []byte("raw bytes"), []byte{1}).Serialize(); err == nil {
		t.Error("raw metadata serialized")
	}
}
