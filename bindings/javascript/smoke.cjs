// The WebAssembly binding in Node, as CI's `bindings` job builds it
// (`wasm-pack build --target nodejs --out-dir pkg-node -- --features wasm`):
// a format written with one of the newest identifiers reads back the same,
// and supportedAlgorithms() is the whole registry.
'use strict';
const assert = require('node:assert/strict');
const path = require('node:path');
const pqc = require(path.join(__dirname, '../../pkg-node/pqc_binary_format.js'));

const names = pqc.WasmAlgorithm.supportedAlgorithms();
for (const name of ['classical', 'ml-kem-1024', 'x25519-mlkem768', 'frodokem-976', 'slh-dsa-sha2-256f']) {
    assert.ok(names.includes(name), `supportedAlgorithms() lacks ${name}`);
}

const algorithm = new pqc.WasmAlgorithm('x25519-mlkem768');
assert.equal(algorithm.id, 0x0208);
const metadata = new pqc.WasmPqcMetadata(new pqc.WasmEncParameters(new Uint8Array(12).fill(1), new Uint8Array(16).fill(2)));
const data = new Uint8Array([1, 2, 3, 4, 5]);
const bytes = new pqc.WasmPqcBinaryFormat(algorithm, metadata, data).toBytes();
const back = pqc.WasmPqcBinaryFormat.fromBytes(bytes);
assert.equal(back.algorithm.id, 0x0208);
assert.deepEqual(Array.from(back.data), Array.from(data));
// The metadata a reader decrypts with reads back, custom fields included
const read = back.metadata;
assert.deepEqual(Array.from(read.encParams.iv), Array(12).fill(1));
assert.deepEqual(Array.from(read.encParams.tag), Array(16).fill(2));
read.addCustom('key-id', new TextEncoder().encode('example'));

// An authenticated envelope (flag bit 2): read with its key, refused without
const key = Uint8Array.from({ length: 32 }, (_, i) => i);
const keyed = pqc.WasmPqcBinaryFormat.withFlags(algorithm, new pqc.WasmFormatFlags().withAdditionalAuth(), read, data);
const sealed = keyed.toBytesAuthenticated(key);
assert.equal(sealed.length, keyed.totalSize());
const opened = pqc.WasmPqcBinaryFormat.fromBytesAuthenticated(sealed, key);
assert.deepEqual(Array.from(opened.data), Array.from(data));
assert.equal(new TextDecoder().decode(opened.metadata.getCustom('key-id')), 'example');
assert.throws(() => pqc.WasmPqcBinaryFormat.fromBytes(sealed));
const other = key.slice();
other[0] ^= 1;
assert.throws(() => pqc.WasmPqcBinaryFormat.fromBytesAuthenticated(sealed, other));
assert.deepEqual(Array.from(keyed.headerAssociatedData()), Array.from(sealed.slice(0, 8)));

console.log(`JavaScript binding ${pqc.getVersion()}: ${names.length} algorithms, round trip of ${bytes.length} bytes, authenticated ${sealed.length}`);
