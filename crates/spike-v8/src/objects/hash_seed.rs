//! Порт `HashSeed` из `v8/src/numbers/hash-seed.h` эталона R0 для целевой
//! конфигурации (gn args: v8_use_default_hasher_secret=true,
//! v8_enable_seeded_array_index_hash=false — сверено с реестром
//! registry/gn-args-mac.tsv и дефолтами BUILD.gn).
//!
//! Соответствие имён: `HashSeed` → [`HashSeed`] (значение-владелец вместо
//! вида-указателя на Data в корнях — форма оригинала над байтовым
//! массивом; в целевой конфигурации секреты всегда дефолтные, поэтому
//! владение эквивалентно), `seed()` → [`HashSeed::seed`], `secret()` →
//! [`HashSeed::secret`], `Default()` → [`HashSeed::default`] и трейтовому
//! Default (seed 0, секреты RAPIDHASH_DEFAULT_SECRET валидированного
//! rapidhash порта). InitializeRoots с RNG/флагами — слой isolate;
//! [`HashSeed::with_seed`] покрывает ветку default-secret из него.

use crate::base::hashing::{K_RAPHIDHASH_SECRET1, K_RAPHIDHASH_SECRET2, K_RAPHIDHASH_SECRET3};

/// Число секретов rapidhash в данных сида (kSecretsCount эталона).
pub const K_SECRETS_COUNT: usize = 3;
/// Дефолтные секреты rapidhash (RAPIDHASH_DEFAULT_SECRET vendored заголовка).
pub const K_DEFAULT_SECRET: [u64; K_SECRETS_COUNT] =
    [K_RAPHIDHASH_SECRET1, K_RAPHIDHASH_SECRET2, K_RAPHIDHASH_SECRET3];

/// Представление сида хеширования строк (HashSeed в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HashSeed {
    seed_: u64,
    secrets_: [u64; K_SECRETS_COUNT],
}

impl HashSeed {
    /// Дефолтный сид: seed 0 и дефолтные секреты (kDefaultSeed эталона).
    pub const fn new_default() -> Self {
        HashSeed { seed_: 0, secrets_: K_DEFAULT_SECRET }
    }

    /// Сид с заданным мета-значением и дефолтными секретами целевой
    /// конфигурации (ветка V8_USE_DEFAULT_HASHER_SECRET в InitializeRoots).
    ///
    /// Вход: `seed`. Выход: HashSeed с дефолтными секретами.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn with_seed(seed_: u64) -> Self {
        HashSeed { seed_, secrets_: K_DEFAULT_SECRET }
    }

    /// Мета-сид (--hash-seed или случайный в isolate, 0 по умолчанию).
    pub const fn seed(self) -> u64 {
        self.seed_
    }

    /// Три секрета rapidhash.
    pub const fn secret(&self) -> &[u64; K_SECRETS_COUNT] {
        &self.secrets_
    }
}

impl Default for HashSeed {
    /// Дефолтный сид как HashSeed::Default() эталона.
    fn default() -> Self {
        HashSeed::new_default()
    }
}

#[cfg(test)]
mod tests {
    use super::super::hash_seed::HashSeed;
    use crate::base::hashing::{K_RAPHIDHASH_SECRET1, K_RAPHIDHASH_SECRET2, K_RAPHIDHASH_SECRET3};

    /// Проверяет значение по умолчанию целевой конфигурации и override seed.
    #[test]
    fn hash_seed_default_and_override() {
        let default = HashSeed::default();
        assert_eq!(default.seed(), 0);
        assert_eq!(
            default.secret(),
            &[K_RAPHIDHASH_SECRET1, K_RAPHIDHASH_SECRET2, K_RAPHIDHASH_SECRET3]
        );
        let seeded = HashSeed::with_seed(12345);
        assert_eq!(seeded.seed(), 12345);
        assert_eq!(seeded.secret(), default.secret());
        assert_ne!(seeded, default);
        assert_eq!(HashSeed::default(), default);
    }
}
