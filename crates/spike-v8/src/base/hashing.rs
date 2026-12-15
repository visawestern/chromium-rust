//! Порт `v8/src/base/hashing.h` эталона R0: целочисленные хеши и Hasher.
//!
//! Строковый rapidhash вынесен отдельно и здесь не портируется;
//! `hash64` использует rapid_mix с секретами из vendored rapidhash.

/// Секрет 1 rapidhash по умолчанию (vendored secret.h эталона).
pub const K_RAPHIDHASH_SECRET1: u64 = 0x2d35_8dcc_aa6c_78a5;
/// Секрет 2 rapidhash по умолчанию.
pub const K_RAPHIDHASH_SECRET2: u64 = 0x8bb8_4b93_962e_acc9;

/// Смешивает два 64-битных значения 128-битным умножением (rapid_mix).
///
/// Вход: `a`; `b`.
/// Выход: старшие 64 бита произведения, сложенные по xor с младшими.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn rapid_mix(a: u64, b: u64) -> u64 {
    let r = u128::from(a) * u128::from(b);
    (r as u64) ^ (r >> 64) as u64
}

/// Канонический 64-битный целочисленный хеш (hash64 на 64-битной цели).
///
/// Вход: `key`.
/// Выход: хеш.
/// Зависимости: [`rapid_mix`]. Побочные эффекты: нет.
pub fn hash64(key: u64) -> u64 {
    rapid_mix(key ^ K_RAPHIDHASH_SECRET1, key ^ K_RAPHIDHASH_SECRET2)
}

/// Канонический 32-битный целочисленный хеш (hash32 на 64-битной цели).
///
/// Вход: `key`.
/// Выход: хеш как u32 от hash64.
/// Зависимости: [`hash64`]. Побочные эффекты: нет.
pub fn hash32(key: u32) -> u32 {
    hash64(u64::from(key)) as u32
}

/// Комбинирует два хеша (hash_combine, 64-битный вариант MurmurHash).
///
/// Вход: `seed`; `hash`.
/// Выход: объединённое зерно.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn hash_combine(seed: usize, hash: usize) -> usize {
    const M: usize = 0xc6a4_a793_5bd1_e995usize;
    const R: u32 = 47;
    let mut h = hash;
    h = h.wrapping_mul(M);
    h ^= h >> R;
    h = h.wrapping_mul(M);
    let mut s = seed;
    s ^= h;
    s = s.wrapping_mul(M);
    s
}

/// Значение с хешем в смысле V8 `hash_value`.
pub trait V8Hash {
    /// Вычисляет хеш значения.
    fn v8_hash(&self) -> usize;
}

impl V8Hash for bool {
    /// Хеш bool как тривиальный: 0 или 1.
    fn v8_hash(&self) -> usize {
        usize::from(*self)
    }
}

impl V8Hash for u8 {
    /// Тривиальный хеш u8.
    fn v8_hash(&self) -> usize {
        usize::from(*self)
    }
}

impl V8Hash for u16 {
    /// Тривиальный хеш u16.
    fn v8_hash(&self) -> usize {
        usize::from(*self)
    }
}

impl V8Hash for u32 {
    /// Хеш u32 через hash32.
    fn v8_hash(&self) -> usize {
        usize::try_from(hash32(*self)).unwrap_or(usize::MAX)
    }
}

impl V8Hash for u64 {
    /// Хеш u64 через hash64.
    fn v8_hash(&self) -> usize {
        hash64(*self) as usize
    }
}

impl V8Hash for usize {
    /// Хеш usize как u64 на 64-битной цели.
    fn v8_hash(&self) -> usize {
        hash64(*self as u64) as usize
    }
}

impl V8Hash for i8 {
    /// Хеш i8 через биты u8.
    fn v8_hash(&self) -> usize {
        (*self as u8).v8_hash()
    }
}

impl V8Hash for i16 {
    /// Хеш i16 через биты u16.
    fn v8_hash(&self) -> usize {
        (*self as u16).v8_hash()
    }
}

impl V8Hash for i32 {
    /// Хеш i32 через биты u32.
    fn v8_hash(&self) -> usize {
        (*self as u32).v8_hash()
    }
}

impl V8Hash for i64 {
    /// Хеш i64 через биты u64.
    fn v8_hash(&self) -> usize {
        (*self as u64).v8_hash()
    }
}

impl V8Hash for f32 {
    /// Хеш f32: нули (включая -0.0) дают 0, иначе хеш бит как u32.
    fn v8_hash(&self) -> usize {
        if *self != 0.0 {
            self.to_bits().v8_hash()
        } else {
            0
        }
    }
}

impl V8Hash for f64 {
    /// Хеш f64: нули дают 0, иначе хеш бит как u64.
    fn v8_hash(&self) -> usize {
        if *self != 0.0 {
            self.to_bits().v8_hash()
        } else {
            0
        }
    }
}

impl<T> V8Hash for *const T {
    /// Хеш указателя как адреса через hash64.
    fn v8_hash(&self) -> usize {
        hash64(*self as u64) as usize
    }
}

impl<T> V8Hash for *mut T {
    /// Хеш мутабельного указателя как адреса через hash64.
    fn v8_hash(&self) -> usize {
        hash64(*self as u64) as usize
    }
}

impl<T: V8Hash, const N: usize> V8Hash for [T; N] {
    /// Хеш массива последовательным комбинированием элементов.
    fn v8_hash(&self) -> usize {
        let mut hasher = Hasher::new();
        for item in self {
            hasher.add(item);
        }
        hasher.hash()
    }
}

impl<A: V8Hash, B: V8Hash> V8Hash for (A, B) {
    /// Хеш пары комбинированием обоих хешей.
    fn v8_hash(&self) -> usize {
        Hasher::combine2(&self.0, &self.1)
    }
}

/// Комбинатор хешей V8 (base::Hasher).
#[derive(Debug, Default, Clone, Copy)]
pub struct Hasher {
    hash_: usize,
}

impl Hasher {
    /// Создаёт хешер с нулевым зерном.
    pub fn new() -> Self {
        Hasher { hash_: 0 }
    }

    /// Создаёт хешер с заданным зерном.
    ///
    /// Вход: `seed`.
    /// Выход: хешер.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn with_seed(seed: usize) -> Self {
        Hasher { hash_: seed }
    }

    /// Текущий хеш.
    ///
    /// Вход: нет.
    /// Выход: накопленное значение.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn hash(&self) -> usize {
        self.hash_
    }

    /// Комбинирует готовый хеш в текущий.
    ///
    /// Вход: `other_hash`.
    /// Выход: изменяемая ссылка для цепочек.
    /// Зависимости: [`hash_combine`]. Побочные эффекты: обновляет текущий хеш.
    pub fn add_hash(&mut self, other_hash: usize) -> &mut Self {
        self.hash_ = hash_combine(self.hash_, other_hash);
        self
    }

    /// Комбинирует хеш значения.
    ///
    /// Вход: `value`.
    /// Выход: изменяемая ссылка для цепочек.
    /// Зависимости: [`V8Hash`]. Побочные эффекты: обновляет текущий хеш.
    pub fn add<T: V8Hash>(&mut self, value: &T) -> &mut Self {
        self.add_hash(value.v8_hash())
    }

    /// Комбинирует диапазон значений.
    ///
    /// Вход: `items` — итерируемые значения.
    /// Выход: изменяемая ссылка для цепочек.
    /// Зависимости: [`V8Hash`]. Побочные эффекты: обновляет текущий хеш.
    pub fn add_range<'a, T: V8Hash + 'a>(&mut self, items: impl Iterator<Item = &'a T>) -> &mut Self {
        for item in items {
            self.add(item);
        }
        self
    }

    /// Комбинирует два значения в один хеш (Hasher::Combine для пары).
    ///
    /// Вход: `a`; `b`.
    /// Выход: combined hash.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn combine2<A: V8Hash, B: V8Hash>(a: &A, b: &B) -> usize {
        let mut h = Hasher::new();
        h.add(a);
        h.add(b);
        h.hash()
    }
}

/// Секрет 3 rapidhash по умолчанию.
pub const K_RAPHIDHASH_SECRET3: u64 = 0x4b33_a62e_d433_d4a3;

/// Полное умножение 64x64 в 128 и смесь (rapid_mix из rapidhash.h).
fn rapid_mix128(a: u64, b: u64) -> (u64, u64) {
    let r = u128::from(a) * u128::from(b);
    (r as u64, (r >> 64) as u64)
}

/// Читает 64 бита little-endian без выравнивания.
fn read64(data: &[u8], pos: usize) -> u64 {
    u64::from_le_bytes(data[pos..pos + 8].try_into().unwrap())
}

/// Читает 32 бита little-endian без выравнивания в u64.
fn read32(data: &[u8], pos: usize) -> u64 {
    u64::from(u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()))
}

/// Читает 1–3 байта с распределением по 64 битам (ReadSmall).
fn read_small(data: &[u8], k: usize) -> u64 {
    (u64::from(data[0]) << 56) | (u64::from(data[k >> 1]) << 32) | u64::from(data[k - 1])
}

/// Хеш байтов rapidhash с заданным зерном и секретом по умолчанию.
///
/// Вход: `data`; `seed`.
/// Выход: 64-битный хеш.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn rapidhash(data: &[u8], seed: u64) -> u64 {
    let secret = [K_RAPHIDHASH_SECRET1, K_RAPHIDHASH_SECRET2, K_RAPHIDHASH_SECRET3];
    rapidhash_with_secret(data, seed, &secret)
}

/// Хеш байтов rapidhash с явным секретом-триплетом.
///
/// Вход: `data`; `seed`; `secret` из трёх значений.
/// Выход: 64-битный хеш.
/// Зависимости: [`rapid_mix`]. Побочные эффекты: нет.
pub fn rapidhash_with_secret(data: &[u8], seed_in: u64, secret: &[u64; 3]) -> u64 {
    let len = data.len() as u64;
    let mut seed = seed_in ^ rapid_mix(seed_in ^ secret[0], secret[1]) ^ len;
    let (mut a, mut b);
    if data.len() <= 16 {
        if data.len() >= 4 {
            let last = data.len() - 4;
            a = (read32(data, 0) << 32) | read32(data, last);
            let delta = (data.len() & 24) >> (data.len() >> 3);
            b = (read32(data, delta) << 32) | read32(data, last - delta);
        } else if !data.is_empty() {
            a = read_small(data, data.len());
            b = 0;
        } else {
            a = 0;
            b = 0;
        }
    } else {
        let mut i = data.len();
        let mut p = 0usize;
        if i > 48 {
            let mut see1 = seed;
            let mut see2 = seed;
            loop {
                seed = rapid_mix(read64(data, p) ^ secret[0], read64(data, p + 8) ^ seed);
                see1 = rapid_mix(read64(data, p + 16) ^ secret[1], read64(data, p + 24) ^ see1);
                see2 = rapid_mix(read64(data, p + 32) ^ secret[2], read64(data, p + 40) ^ see2);
                p += 48;
                i -= 48;
                if i < 48 {
                    break;
                }
            }
            seed ^= see1 ^ see2;
        }
        if i > 16 {
            seed = rapid_mix(read64(data, p) ^ secret[2], read64(data, p + 8) ^ seed ^ secret[1]);
            if i > 32 {
                seed = rapid_mix(read64(data, p + 16) ^ secret[2], read64(data, p + 24) ^ seed);
            }
        }
        a = read64(data, p + i - 16);
        b = read64(data, p + i - 8);
    }
    a ^= secret[1];
    b ^= seed;
    let (lo, hi) = rapid_mix128(a, b);
    rapid_mix(lo ^ secret[0] ^ len, hi ^ secret[1])
}

/// Хеш байтов с нулевым зерном (как у строковых хешей V8 с умолчанием).
///
/// Вход: `data`.
/// Выход: 64-битный хеш.
/// Зависимости: [`rapidhash`]. Побочные эффекты: нет.
pub fn hash_bytes(data: &[u8]) -> u64 {
    rapidhash(data, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяет rapidhash по векторам настоящего заголовка эталона.
    #[test]
    fn rapidhash_vectors() {
        assert_eq!(hash_bytes(b""), 0x9322_8a4d_e0ee_c5a2);
        assert_eq!(hash_bytes(b"a"), 0xf60a_fd8e_64f7_2c4b);
        assert_eq!(hash_bytes(b"hello"), 0x7f36_b440_45d6_8ab0);
        assert_eq!(
            hash_bytes(b"hello world, this is a longer test string for rapidhash!!"),
            0xfa3d_8c26_c6a4_936d
        );
        let pattern: Vec<u8> = (0..100u32).map(|i| (i.wrapping_mul(37).wrapping_add(11)) as u8).collect();
        assert_eq!(hash_bytes(&pattern), 0xed6e_d8bd_1058_30b0);
        assert_eq!(rapidhash(&pattern, 12345), 0x1f11_3de2_b7a4_1962);
    }

    /// Проверяет хеши целых и Hasher по формулам эталона на фиксированных входах.
    #[test]
    fn integer_hashes_match_formulas() {
        assert_eq!(hash_combine(0, 0), 0);
        assert_eq!(0u32.v8_hash(), hash32(0) as usize);
        assert_eq!(42u32.v8_hash(), hash32(42) as usize);
        assert_eq!(42u64.v8_hash(), hash64(42) as usize);
        assert_eq!((-1i32).v8_hash(), hash32(0xffff_ffff) as usize);
        assert_eq!(0.0f32.v8_hash(), 0);
        assert_eq!((-0.0f64).v8_hash(), 0);
        let mut h = Hasher::new();
        h.add(&1u32).add(&2u32);
        assert_eq!(h.hash(), Hasher::combine2(&1u32, &2u32));
        let arr = [1u32, 2, 3];
        let mut expected = Hasher::new();
        expected.add(&1u32).add(&2u32).add(&3u32);
        assert_eq!(arr.v8_hash(), expected.hash());
    }
}
