package pqcbinaryformat

import (
	"crypto/sha3"
	"encoding/binary"
)

// kmacRate is cSHAKE256's rate in bytes: the block bytepad() pads the key to.
const kmacRate = 136

// kmac256 is KMAC256 (NIST SP 800-185 section 4): cSHAKE256 with the
// function name "KMAC" over bytepad(encode_string(key), 136) || data ||
// right_encode(8 * outLen). The padded key is wiped once absorbed.
func kmac256(key, data []byte, outLen int, customization []byte) []byte {
	h := sha3.NewCSHAKE256([]byte("KMAC"), customization)
	prefix := leftEncode(kmacRate)
	prefix = append(prefix, leftEncode(uint64(len(key))*8)...)
	prefix = append(prefix, key...)
	if r := len(prefix) % kmacRate; r != 0 {
		prefix = append(prefix, make([]byte, kmacRate-r)...)
	}
	h.Write(prefix)
	clear(prefix)
	h.Write(data)
	h.Write(rightEncode(uint64(outLen) * 8))
	out := make([]byte, outLen)
	h.Read(out)
	return out
}

// leftEncode is left_encode (SP 800-185 section 2.3.1): the byte count n,
// then x in n bytes.
func leftEncode(x uint64) []byte {
	var be [8]byte
	binary.BigEndian.PutUint64(be[:], x)
	skip := 0
	for skip < 7 && be[skip] == 0 {
		skip++
	}
	return append([]byte{byte(8 - skip)}, be[skip:]...)
}

// rightEncode is right_encode (SP 800-185 section 2.3.1): x in n bytes,
// then the byte count n.
func rightEncode(x uint64) []byte {
	var be [8]byte
	binary.BigEndian.PutUint64(be[:], x)
	skip := 0
	for skip < 7 && be[skip] == 0 {
		skip++
	}
	return append(append([]byte{}, be[skip:]...), byte(8-skip))
}
