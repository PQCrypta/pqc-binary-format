package pqcbinaryformat

import (
	"bytes"
	"crypto/sha256"
	"encoding/binary"
	"encoding/hex"
	"errors"
	"testing"
)

// The known-answer envelope: the bytes the Rust crate writes for these
// inputs (its tests/authenticated.rs holds the same hex)
const knownAnswer = "" +
	"50514301010202045c0000007b22656e6372797074696f6e5f706172616d73223a7b226976223a22" +
	"45524552455245524552455245524552222c22706172616d73223a7b7d2c22746167223a22496949" +
	"694969496949694969496949694969496949673d3d227d7d11000000000000005051432062696e61" +
	"727920666f726d61742c2b4c9454af0c5cf9ed26265337eef790ba9bcd27a5ff423b95b3cfadba63" +
	"1a0803bfc211d08518d0fc992ffa6bd55d26024e74a2b84de319d952db7e41889c"

func knownKey() []byte {
	key := make([]byte, 32)
	for i := range key {
		key[i] = byte(i)
	}
	return key
}

func knownBytes(t *testing.T) []byte {
	t.Helper()
	known, err := hex.DecodeString(knownAnswer)
	if err != nil {
		t.Fatal(err)
	}
	return known
}

func TestKmac256MatchesTheNistSamples(t *testing.T) {
	key := make([]byte, 32)
	for i := range key {
		key[i] = byte(0x40 + i)
	}
	long := make([]byte, 200)
	for i := range long {
		long[i] = byte(i)
	}
	for _, tc := range []struct {
		data, custom []byte
		expected     string
	}{
		{[]byte{0, 1, 2, 3}, []byte("My Tagged Application"), "20c570c31346f703c9ac36c61c03cb64c3970d0cfc787e9b79599d273a68d2f7f69d4cc3de9d104a351689f27cf6f5951f0103f33f4f24871024d9c27773a8dd"},
		{long, nil, "75358cf39e41494e949707927cee0af20a3ff553904c86b08f21cc414bcfd691589d27cf5e15369cbbff8b9a4c2eb17800855d0235ff635da82533ec6b759b69"},
		{long, []byte("My Tagged Application"), "b58618f71f92e1d56c1b8c55ddd7cd188b97b4ca4d99831eb2699a837da2e4d970fbacfde50033aea585f1a2708510c32d07880801bd182898fe476876fc8965"},
	} {
		if got := hex.EncodeToString(kmac256(key, tc.data, 64, tc.custom)); got != tc.expected {
			t.Errorf("KMAC256 = %s, want %s", got, tc.expected)
		}
	}
}

// The Rust crate's envelope reads here with the key, and writes back to the
// same bytes
func TestTheKnownAnswerEnvelope(t *testing.T) {
	known := knownBytes(t)
	parsed, err := ParseAuthenticated(known, knownKey())
	if err != nil {
		t.Fatalf("ParseAuthenticated: %v", err)
	}
	if parsed.AlgorithmID != AlgorithmMlKem1024 || parsed.Flags != FlagAuthenticated || string(parsed.Data) != "PQC binary format" {
		t.Fatalf("read %v", parsed)
	}
	again, err := New(parsed.AlgorithmID, parsed.Metadata, parsed.Data).withFlags(parsed.Flags).SerializeAuthenticated(knownKey())
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(again, known) {
		t.Fatalf("wrote %x, want %x", again, known)
	}
	if parsed.Size() != len(known) {
		t.Errorf("Size() = %d, want %d", parsed.Size(), len(known))
	}
}

func (f *PqcBinaryFormat) withFlags(flags byte) *PqcBinaryFormat {
	f.Flags = flags
	return f
}

func sealed(t *testing.T) []byte {
	t.Helper()
	format := New(AlgorithmMlKem1024, section(t, Metadata{Custom: map[string][]byte{"k": []byte("v")}}), []byte("payload")).withFlags(FlagAuthenticated)
	out, err := format.SerializeAuthenticated(knownKey())
	if err != nil {
		t.Fatal(err)
	}
	return out
}

func rechecksum(b []byte, at int) {
	sum := sha256.Sum256(b[:at])
	copy(b[at:at+32], sum[:])
}

func TestAnotherKeyOrAChangedByteDoesNotAuthenticate(t *testing.T) {
	envelope := sealed(t)
	other := knownKey()
	other[31] ^= 1
	if _, err := ParseAuthenticated(envelope, other); !errors.Is(err, ErrAuthenticationFailed) {
		t.Errorf("another key: %v", err)
	}
	checksumAt := len(envelope) - AuthTagSize - 32
	for i := 0; i < checksumAt; i++ {
		changed := bytes.Clone(envelope)
		changed[i] ^= 1
		rechecksum(changed, checksumAt)
		if _, err := ParseAuthenticated(changed, knownKey()); err == nil {
			t.Fatalf("byte %d changed and accepted", i)
		}
	}
}

func TestAStrippedTagIsRefusedByTheKeyedReader(t *testing.T) {
	envelope := sealed(t)
	stripped := bytes.Clone(envelope[:len(envelope)-AuthTagSize])
	stripped[7] &^= FlagAuthenticated
	rechecksum(stripped, len(stripped)-32)
	if _, err := Parse(stripped); err != nil {
		t.Fatalf("Parse: %v", err)
	}
	if _, err := ParseAuthenticated(stripped, knownKey()); !errors.Is(err, ErrNotAuthenticated) {
		t.Errorf("ParseAuthenticated: %v", err)
	}
}

func TestTheFlagAndTheKeyGoTogether(t *testing.T) {
	if _, err := Parse(sealed(t)); !errors.Is(err, ErrAuthenticationKeyRequired) {
		t.Errorf("Parse of an authenticated envelope: %v", err)
	}
	keyed := New(AlgorithmHybrid, section(t, Metadata{}), []byte{1}).withFlags(FlagAuthenticated)
	if _, err := keyed.Serialize(); !errors.Is(err, ErrAuthenticationKeyRequired) {
		t.Errorf("Serialize of an authenticated envelope: %v", err)
	}
	if _, err := New(AlgorithmHybrid, section(t, Metadata{}), []byte{1}).SerializeAuthenticated(knownKey()); !errors.Is(err, ErrNotAuthenticated) {
		t.Errorf("SerializeAuthenticated of a plain one: %v", err)
	}
	if _, err := keyed.SerializeAuthenticated(make([]byte, AuthKeyMinSize-1)); !errors.Is(err, ErrShortKey) {
		t.Errorf("a short key: %v", err)
	}
	if _, err := ParseAuthenticated(sealed(t), make([]byte, AuthKeyMinSize-1)); !errors.Is(err, ErrShortKey) {
		t.Errorf("a short key: %v", err)
	}
}

func TestATruncatedAuthenticatedEnvelopeIsRefused(t *testing.T) {
	envelope := sealed(t)
	for n := 0; n < len(envelope); n++ {
		if _, err := ParseAuthenticated(envelope[:n], knownKey()); err == nil {
			t.Fatalf("%d bytes accepted", n)
		}
	}
}

// A data length near 2^64 once converted to a negative int and panicked on
// the slice; every length is now checked against the bytes there first
func TestAHugeDataLengthIsRefusedNotAPanic(t *testing.T) {
	metadata := section(t, Metadata{})
	plain, err := New(AlgorithmHybrid, metadata, nil).Serialize()
	if err != nil {
		t.Fatal(err)
	}
	for _, n := range []uint64{1<<64 - 16, 1<<64 - 1, 1 << 63, 1 << 40} {
		changed := bytes.Clone(plain)
		binary.LittleEndian.PutUint64(changed[12+len(metadata):], n)
		if _, err := Parse(changed); !errors.Is(err, ErrInvalidLength) {
			t.Errorf("data length %#x: %v", n, err)
		}
	}
	// And a metadata length past the end
	changed := bytes.Clone(plain)
	binary.LittleEndian.PutUint32(changed[8:], 0xFFFFFFFF)
	if _, err := Parse(changed); !errors.Is(err, ErrInvalidLength) {
		t.Errorf("metadata length: %v", err)
	}
}

func TestReservedFlagsAndUnknownAlgorithmsAreRefused(t *testing.T) {
	for bit := 4; bit < 8; bit++ {
		format := New(AlgorithmHybrid, section(t, Metadata{}), []byte{1}).withFlags(1 << bit)
		if _, err := format.Serialize(); !errors.Is(err, ErrReservedFlags) {
			t.Errorf("bit %d: %v", bit, err)
		}
		plain, err := New(AlgorithmHybrid, section(t, Metadata{}), []byte{1}).Serialize()
		if err != nil {
			t.Fatal(err)
		}
		plain[7] = 1 << bit
		rechecksum(plain, len(plain)-32)
		if _, err := Parse(plain); !errors.Is(err, ErrReservedFlags) {
			t.Errorf("bit %d on the wire: %v", bit, err)
		}
	}
	if _, err := New(0xFFFF, section(t, Metadata{}), []byte{1}).Serialize(); !errors.Is(err, ErrUnknownAlgorithm) {
		t.Errorf("unknown algorithm: %v", err)
	}
}

func TestTheAssociatedDataIsTheHeader(t *testing.T) {
	envelope := sealed(t)
	parsed, err := ParseAuthenticated(envelope, knownKey())
	if err != nil {
		t.Fatal(err)
	}
	aad := parsed.HeaderAssociatedData()
	if !bytes.Equal(aad[:], envelope[:8]) {
		t.Errorf("associated data %x, header %x", aad, envelope[:8])
	}
	if AssociatedData(AlgorithmMlKem1024, 0) == aad {
		t.Error("the flags are not in the associated data")
	}
}
