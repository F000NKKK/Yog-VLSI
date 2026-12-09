# -*- coding: utf-8 -*-
"""SDAT v2 (substrate-data 0.4.0) parser/writer for Yog .yres strings.

Format (from /d/substrate-data-0.4.0/src/wire/binary/):
  header: "SDAT" + version byte (2)
  values: tag byte, then payload per tag.
    0 NULL, 1 FALSE, 2 TRUE, 3 INT(zigzag varint), 4 FLOAT f64le, 5 STR,
    6 LIST(varint count + values), 7 MAP(varint count + key/value pairs),
    8 REF(kind str + id str), 9 BYTES(varint len + bytes), 10 INTS,
    11 STREAM, 12 FLOAT32, 13 FLOATS, 14 FLOATS32,
    15 MAP_SHAPE(shape marker varint + values, no per-value key),
    16 RECORDS(varint count + shape + count*values)
    32..63: STR_INDEX (string table index t-32, no payload)
    128..255: inline int = t - 144
  strings (string_index): varint v; odd => new string, len = v>>1 + UTF-8
  bytes (joins table); even => table reference, index v>>1.
  shape marker: varint m; odd => written shape, key count = m>>1 + keys;
  even => named shape, number = m>>1.
Writer conventions (writer.rs / writer_record.rs):
  str value: interner lookup by bytes; if idx<32 -> tag 32+idx;
  else tag 5 + varint(idx<<1) ref, or varint((len<<1)|1) + bytes (new).
  map -> tag 15 MAP_SHAPE + shape(keys) + values (empty map -> tag 7 + 0).
  shape: named if key-string-number sequence seen before (varint num<<1),
  else varint((n<<1)|1) + each key string (find computed before writes).
"""
import struct, sys

def read_varint(b, i):
    n = 0; shift = 0
    while shift < 64:
        byte = b[i]; i += 1
        n |= (byte & 0x7F) << shift
        if byte & 0x80 == 0:
            return n, i
        shift += 7
    raise ValueError("varint too long")

def unzigzag(z):
    return (z >> 1) ^ -(z & 1)

def zigzag(n):
    return (n << 1) ^ (n >> 63) if n < 0 else n << 1

class Reader:
    def __init__(self, b):
        self.b = b; self.i = 0
        self.strings = []   # string table (order of first write)
        self.shapes = []    # shape table: list of key-index lists

    def string_index(self):
        v, self.i = read_varint(self.b, self.i)
        if v & 1 == 0:
            idx = v >> 1
            if idx >= len(self.strings):
                raise ValueError(f"string {idx} not in table")
            return idx
        ln = v >> 1
        s = self.b[self.i:self.i+ln].decode('utf-8'); self.i += ln
        self.strings.append(s)
        return len(self.strings) - 1

    def shape_spec(self):
        m, self.i = read_varint(self.b, self.i)
        if m & 1 == 0:
            num = m >> 1
            if num >= len(self.shapes):
                raise ValueError(f"shape {num} not defined")
            return num
        n = m >> 1
        keys = [self.string_index() for _ in range(n)]
        if len(set(keys)) != len(keys):
            raise ValueError("duplicate shape keys")
        self.shapes.append(keys)
        return len(self.shapes) - 1

    def value(self):
        t = self.b[self.i]; self.i += 1
        if t == 0: return None
        if t == 1: return False
        if t == 2: return True
        if t == 3:
            v, self.i = read_varint(self.b, self.i); return unzigzag(v)
        if t == 4:
            v = struct.unpack_from('<d', self.b, self.i)[0]; self.i += 8; return v
        if t == 5: return self.strings[self.string_index()]
        if t == 6:
            n, self.i = read_varint(self.b, self.i)
            return [self.value() for _ in range(n)]
        if t == 7:
            n, self.i = read_varint(self.b, self.i)
            return {self.strings[self.string_index()]: self.value() for _ in range(n)}
        if t == 8:
            kind = self.strings[self.string_index()]
            id_ = self.strings[self.string_index()]
            return ('REF', kind, id_)
        if t == 9:
            n, self.i = read_varint(self.b, self.i)
            v = bytes(self.b[self.i:self.i+n]); self.i += n; return ('BYTES', v)
        if t == 10:
            n, self.i = read_varint(self.b, self.i)
            vals = []
            for _ in range(n):
                v, self.i = read_varint(self.b, self.i); vals.append(unzigzag(v))
            return vals
        if t == 11:
            n = struct.unpack_from('<I', self.b, self.i)[0]; self.i += 4
            v = bytes(self.b[self.i:self.i+n]); self.i += n; return ('STREAM', v)
        if t == 12:
            v = struct.unpack_from('<f', self.b, self.i)[0]; self.i += 4; return v
        if t == 13:
            n, self.i = read_varint(self.b, self.i)
            return [struct.unpack_from('<d', self.b, self.i+8*k)[0] for k in range(n)] and (('FLOATS', self.i, n)) if False else self._floats(n, 8)
        if t == 14:
            n, self.i = read_varint(self.b, self.i)
            return self._floats32(n)
        if t == 15:
            shape = self.shape_spec()
            return {self.strings[k]: self.value() for k in self.shapes[shape]}
        if t == 16:
            n, self.i = read_varint(self.b, self.i)
            shape = self.shape_spec()
            return [{self.strings[k]: self.value() for k in self.shapes[shape]} for _ in range(n)]
        if 32 <= t < 64: return self.strings[t - 32]
        if t >= 128: return t - 144
        raise ValueError(f"unknown tag {t} at {self.i-1}")

    def _floats(self, n, w):
        out = [struct.unpack_from('<d', self.b, self.i+8*k)[0] for k in range(n)]
        self.i += 8*n
        return out

    def _floats32(self, n):
        out = [struct.unpack_from('<f', self.b, self.i+4*k)[0] for k in range(n)]
        self.i += 4*n
        return out

class Writer:
    def __init__(self):
        self.out = bytearray(b'SDAT\x02')
        self.spans = []   # (start, len) of each string's bytes, in table order
        self.shapes = []  # list of key-number lists

    # -- string table -------------------------------------------------
    def _find(self, s):
        sb = s.encode('utf-8')
        for n, (at, ln) in enumerate(self.spans):
            if self.out[at:at+ln] == sb:
                return n
        return None

    def put_string(self, s, found):
        if found is not None:
            self.varint(found << 1)
            return found
        sb = s.encode('utf-8')
        self.varint((len(sb) << 1) | 1)
        at = len(self.out)
        self.out += sb
        self.spans.append((at, len(sb)))
        return len(self.spans) - 1

    def str_value(self, s):
        found = self._find(s)
        if found is not None and found < 32:
            self.out.append(32 + found)
        else:
            self.out.append(5)
            self.put_string(s, found)

    def varint(self, n):
        while n > 0x7F:
            self.out.append((n & 0x7F) | 0x80)
            n >>= 7
        self.out.append(n)

    # -- structures ---------------------------------------------------
    def shape(self, keys):
        numbers = [self._find(k) for k in keys]
        if all(x is not None for x in numbers):
            for num, shp in enumerate(self.shapes):
                if shp == numbers:
                    self.varint(num << 1)
                    return num
        self.varint((len(keys) << 1) | 1)
        nums = []
        for k, at in zip(keys, numbers):
            nums.append(self.put_string(k, at))
        self.shapes.append(nums)
        return len(self.shapes) - 1

    def value(self, v):
        if v is None: self.out.append(0)
        elif v is True: self.out.append(2)
        elif v is False: self.out.append(1)
        elif isinstance(v, int): self.out.append(3); self.varint(zigzag(v))
        elif isinstance(v, float): self.out.append(4); self.out += struct.pack('<d', v)
        elif isinstance(v, str): self.str_value(v)
        elif isinstance(v, list):
            self.out.append(6); self.varint(len(v))
            for x in v: self.value(x)
        elif isinstance(v, dict):
            if not v:
                self.out.append(7); self.varint(0); return
            self.out.append(15)
            self.shape(list(v.keys()))
            for x in v.values(): self.value(x)
        else:
            raise ValueError(f"unsupported value {v!r}")

def load(path):
    b = open(path, 'rb').read()
    assert b[:4] == b'SDAT' and b[4] == 2, "not SDAT v2"
    r = Reader(b); r.i = 5
    v = r.value()
    if r.i != len(b):
        raise ValueError(f"trailing bytes: {len(b)-r.i}")
    return v

def dump(v, path):
    w = Writer()
    w.value(v)
    open(path, 'wb').write(bytes(w.out))

def flatten(doc):
    """top map of key -> {value, comment} dicts (or plain values)."""
    out = {}
    for k, sub in doc.items():
        if isinstance(sub, dict):
            out[k] = sub.get('value', sub)
        else:
            out[k] = sub
    return out

if __name__ == '__main__':
    src = sys.argv[1] if len(sys.argv) > 1 else '/d/Yog-VLSI/resources/Strings.yres'
    doc = load(src)
    print(f"parsed {src}: top-level keys={len(doc)}, strings={len(Reader(open(src,'rb').read()).strings) if False else ''}")
    # round-trip check
    w = Writer(); w.value(doc)
    orig = open(src, 'rb').read()
    same = bytes(w.out) == orig
    print(f"round-trip byte-identical: {same}")
    if not same:
        print(f"orig {len(orig)}B vs mine {len(w.out)}B")
        a, b_ = orig, bytes(w.out)
        for i in range(min(len(a), len(b_))):
            if a[i] != b_[i]:
                print(f"first diff at {i}: orig={a[i-4:i+8].hex()} mine={b_[i-4:i+8].hex()}")
                break
