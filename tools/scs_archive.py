"""Reads files of the game archives (.scs, HashFS v2) by their path."""
import mmap
import struct
import zlib

M = 0xFFFFFFFFFFFFFFFF
K0, K1, K2, K3 = 0xC3A5C85C97CB3127, 0xB492B66FBE98F273, 0x9AE16A3B2F90404F, 0xC949D7C7509E6557

def u64(s, i):
    return int.from_bytes(s[i:i + 8], 'little')


def u32(s, i):
    return int.from_bytes(s[i:i + 4], 'little')


def rotate(v, n):
    return ((v >> n) | (v << (64 - n))) & M if n else v


def mix(v):
    return v ^ (v >> 47)


def hash16(u, v):
    mul = 0x9DDFEA08EB382D69
    a = mix(((u ^ v) * mul) & M)
    return mix(((v ^ a) * mul) & M) * mul & M


def weak32(w, x, y, z, a, b):
    a = (a + w) & M
    b = rotate((b + a + z) & M, 21)
    c = a
    a = (a + x + y) & M
    b = (b + rotate(a, 44)) & M
    return (a + z) & M, (b + c) & M


def city64(s):
    """CityHash64 (version 1.0) of a path, the key of an archive entry."""
    n = len(s)
    if n <= 16:
        if n > 8:
            b = u64(s, n - 8)
            return hash16(u64(s, 0), rotate((b + n) & M, n)) ^ b
        if n >= 4:
            return hash16((n + (u32(s, 0) << 3)) & M, u32(s, n - 4))
        if n:
            y, z = s[0] + (s[n >> 1] << 8), n + (s[-1] << 2)
            return mix((y * K2 & M) ^ (z * K3 & M)) * K2 & M
        return K2
    if n <= 32:
        a, b, c, d = u64(s, 0) * K1 & M, u64(s, 8), u64(s, n - 8) * K2 & M, u64(s, n - 16) * K0 & M
        return hash16((rotate((a - b) & M, 43) + rotate(c, 30) + d) & M, (a + rotate(b ^ K3, 20) - c + n) & M)
    if n <= 64:
        def half(a, z, second, third):
            b, c = rotate((a + z) & M, 52), rotate(a, 37)
            a = (a + second) & M
            c = (c + rotate(a, 7)) & M
            a = (a + third) & M
            return (a + z) & M, (b + rotate(a, 31) + c) & M
        vf, vs = half((u64(s, 0) + (n + u64(s, n - 16)) * K0) & M, u64(s, 24), u64(s, 8), u64(s, 16))
        wf, ws = half((u64(s, 16) + u64(s, n - 32)) & M, u64(s, n - 8), u64(s, n - 24), u64(s, n - 16))
        r = mix(((vf + ws) * K2 + (wf + vs) * K0) & M)
        return mix((r * K0 + vs) & M) * K2 & M
    x, y = u64(s, n - 40), (u64(s, n - 16) + u64(s, n - 56)) & M
    z = hash16((u64(s, n - 48) + n) & M, u64(s, n - 24))
    v = weak32(*(u64(s, n - 64 + 8 * i) for i in range(4)), n, z)
    w = weak32(*(u64(s, n - 32 + 8 * i) for i in range(4)), (y + K1) & M, x)
    x = (x * K1 + u64(s, 0)) & M
    for i in range(0, (n - 1) & ~63, 64):
        x = rotate((x + y + v[0] + u64(s, i + 8)) & M, 37) * K1 & M
        y = rotate((y + v[1] + u64(s, i + 48)) & M, 42) * K1 & M
        x ^= w[1]
        y = (y + v[0] + u64(s, i + 40)) & M
        z = rotate((z + w[0]) & M, 33) * K1 & M
        v = weak32(*(u64(s, i + 8 * j) for j in range(4)), v[1] * K1 & M, (x + w[0]) & M)
        w = weak32(*(u64(s, i + 32 + 8 * j) for j in range(4)), (z + w[1]) & M, (y + u64(s, i + 16)) & M)
        z, x = x, z
    return hash16((hash16(v[0], w[0]) + mix(y) * K1 + z) & M, (hash16(v[1], w[1]) + x) & M)


PLAIN, DIRECTORY = 128, 129


class Archive:
    def __init__(self, path):
        with open(path, 'rb') as f:
            self.data = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
        magic, version, _, method, count, entries_size, meta_length, meta_size, entries_at, meta_at = struct.unpack_from('<4sHH4sIIIIQQ', self.data)
        if (magic, version, method) != (b'SCS#', 2, b'CITY'):
            raise ValueError(f'{path}: not a HashFS v2 archive')
        table = self._unpack(entries_at, entries_size, count * 16)
        self.meta = self._unpack(meta_at, meta_size, meta_length)
        self.entries = {h: index for h, index, _, _ in struct.iter_unpack('<QIHH', table)}

    def _unpack(self, at, packed, size):
        raw = self.data[at:at + packed]
        return raw if packed == size else zlib.decompress(raw)

    def read(self, path):
        """Contents of a file, or the raw listing of a directory; None when the archive does not have it."""
        index = self.entries.get(city64(path.encode()))
        if index is None:
            return None
        head = u32(self.meta, index * 4)
        if head >> 24 not in (PLAIN, DIRECTORY):
            raise ValueError(f'{path}: not a plain file')
        packed, size, _, at = struct.unpack_from('<IIII', self.meta, (head & 0xFFFFFF) * 4)
        return self._unpack(at * 16, packed & 0xFFFFFFF, size & 0xFFFFFFF) if packed >> 28 else self.data[at * 16:at * 16 + (packed & 0xFFFFFFF)]

    def listing(self, path):
        """Names of the subdirectories and of the files directly in a directory."""
        listing = self.read(path)
        if listing is None:
            return [], []
        count = u32(listing, 0)
        names, at = [], 4 + count
        for length in listing[4:4 + count]:
            names.append(listing[at:at + length].decode())
            at += length
        return [n[1:] for n in names if n.startswith('/')], [n for n in names if not n.startswith('/')]
