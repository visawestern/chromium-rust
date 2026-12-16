//! Маршрутизация FastKeyAccumulator из `GetKeysFast`,
//! `GetOwnKeysWithUninitializedEnumLength` и `GetFastEnumPropertyKeys`
//! (keys.cc) эталона R0 поверх решения enum cache раундов 206-207.
//!
//! Вход: предикаты карты/объекта вызывающего слоя (own-only,
//! custom elements, dictionary, простые свойства, элементы) и длины.
//! Выход: выбранный путь и флаг simple enum.
//! Зависимости: PropertyDetails сентинел и решение кэша.
//! Побочные эффекты: нет; паника при нарушении DCHECK оригинала.
//! Безопасности: unsafe нет.


use super::property_details::K_INVALID_ENUM_CACHE_SENTINEL;

/// Маршрут GetKeysFast эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysFastPath {
    /// Не own-only или custom elements: MaybeHandle пустой.
    BailToSlow,
    /// Dictionary карта: GetOwnKeysWithElements<false>.
    DictionaryElements,
    /// Enum length карты не инициализирован: попытка инициализации.
    UninitializedEnumLength,
    /// Enum cache валиден: GetOwnKeysWithElements<true>.
    EnumCachePath,
}

/// Маршрут GetKeysFast: own_only = пустой прототип или режим own-only;
/// не own-only или custom elements уходят в медленный путь; dictionary
/// карта собирает элементы; сентинел enum length идёт в инициализацию.
///
/// Вход: `has_empty_prototype`; `own_only_mode`; `is_custom_elements_receiver_map`;
/// `is_dictionary_map`; `enum_length`; `sentinel`. Выход: путь.
/// Зависимости: нет. Побочные эффекты: нет.
pub const fn keys_fast_path_of(
    has_empty_prototype: bool,
    own_only_mode: bool,
    is_custom_elements_receiver_map: bool,
    is_dictionary_map: bool,
    enum_length: i32,
    sentinel: i32,
) -> KeysFastPath {
    let own_only = has_empty_prototype || own_only_mode;
    if !own_only || is_custom_elements_receiver_map {
        return KeysFastPath::BailToSlow;
    }
    if is_dictionary_map {
        return KeysFastPath::DictionaryElements;
    }
    if enum_length == sentinel {
        KeysFastPath::UninitializedEnumLength
    } else {
        KeysFastPath::EnumCachePath
    }
}

/// Маршрут GetOwnKeysWithUninitializedEnumLength эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UninitializedEnumPath {
    /// Элементы на получателе: MaybeHandle пустой, дальше элементы.
    FallbackToElements,
    /// Собственных дескрипторов нет: enum length 0 и пустые ключи.
    EmptyOwnKeys,
    /// Инициализация enum cache по перечислимым свойствам.
    InitializeCache,
}

/// Маршрут неинициализированного enum length: непустые элементы
/// отдают пустой MaybeHandle; нулевое число дескрипторов ставит
/// enum length 0 и даёт пустые ключи; иначе инициализация кэша.
///
/// Вход: `has_nonempty_elements`; `number_of_own_descriptors`.
/// Выход: маршрут. Зависимости: нет. Побочные эффекты: нет.
pub const fn uninitialized_enum_length_path_of(has_nonempty_elements: bool, number_of_own_descriptors: i32) -> UninitializedEnumPath {
    if has_nonempty_elements {
        return UninitializedEnumPath::FallbackToElements;
    }
    if number_of_own_descriptors == 0 {
        return UninitializedEnumPath::EmptyOwnKeys;
    }
    UninitializedEnumPath::InitializeCache
}

/// Маршрут GetFastEnumPropertyKeys эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FastEnumPropertyKeysPath {
    /// Валидный enum length карты: ReduceFixedArrayTo кэша.
    CacheHit,
    /// Общий кэш достаточен: SetEnumLength при простых свойствах и Reduce.
    SharedCacheHit {
        /// Ставить ли enum length карты.
        set_enum_length: bool,
    },
    /// Кэш недостаточен: InitializeFastPropertyEnumCache.
    Initialize,
}

/// Маршрут GetFastEnumPropertyKeys: валидный enum length с DCHECK
/// оригинала (простые свойства, неотрицательность, не больше кэша,
/// равенство перечислимым) даёт попадание; иначе при достаточном общем
/// кэше попадание с опциональной установкой длины; иначе инициализация.
///
/// Вход: `map_enum_length`; `keys_length`; `number_of_enumerable_properties`;
/// `only_has_simple_properties`; `sentinel`. Выход: маршрут.
/// Зависимости: нет. Побочные эффекты: паника при нарушении DCHECK.
pub const fn fast_enum_property_keys_path_of(
    map_enum_length: i32,
    keys_length: u32,
    number_of_enumerable_properties: i32,
    only_has_simple_properties: bool,
    sentinel: i32,
) -> FastEnumPropertyKeysPath {
    if map_enum_length != sentinel {
        assert!(only_has_simple_properties, "GetFastEnumPropertyKeys: валидная длина требует простых свойств");
        assert!(map_enum_length >= 0, "GetFastEnumPropertyKeys: длина неотрицательна");
        assert!(
            (map_enum_length as u32) <= keys_length,
            "GetFastEnumPropertyKeys: длина не больше кэша ключей"
        );
        assert!(
            map_enum_length == number_of_enumerable_properties,
            "GetFastEnumPropertyKeys: длина равна числу перечислимых"
        );
        return FastEnumPropertyKeysPath::CacheHit;
    }
    assert!(number_of_enumerable_properties >= 0, "GetFastEnumPropertyKeys: число перечислимых неотрицательно");
    if (number_of_enumerable_properties as u32) <= keys_length {
        return FastEnumPropertyKeysPath::SharedCacheHit {
            set_enum_length: only_has_simple_properties,
        };
    }
    FastEnumPropertyKeysPath::Initialize
}

/// Флаг simple enum получателя после инициализации:
/// enum length карты больше не сентинел.
pub const fn is_receiver_simple_enum_of(map_enum_length: i32, sentinel: i32) -> bool {
    map_enum_length != sentinel
}

/// Длина усечённого хранилища ключей (ReduceFixedArrayTo): enum length
/// как u32 без учёта фактической ёмкости (RightTrimOrEmpty — слой кучи).
pub const fn reduced_keys_length_of(enum_length: i32) -> u32 {
    enum_length as u32
}

/// Сентинел реестра для вызывающих без аргумента.
pub const K_ACCUMULATOR_SENTINEL: i32 = K_INVALID_ENUM_CACHE_SENTINEL;

#[cfg(test)]
mod tests {
    use super::super::fast_key_accumulator::*;
    use super::super::property_details::K_INVALID_ENUM_CACHE_SENTINEL;

    /// Проверяет маршрут GetKeysFast.
    #[test]
    fn keys_fast_path_routing() {
        assert_eq!(
            keys_fast_path_of(false, false, false, false, 3, K_INVALID_ENUM_CACHE_SENTINEL),
            KeysFastPath::BailToSlow
        );
        assert_eq!(
            keys_fast_path_of(true, false, false, false, 3, K_INVALID_ENUM_CACHE_SENTINEL),
            KeysFastPath::EnumCachePath
        );
        assert_eq!(
            keys_fast_path_of(true, false, true, false, 3, K_INVALID_ENUM_CACHE_SENTINEL),
            KeysFastPath::BailToSlow
        );
        assert_eq!(
            keys_fast_path_of(true, false, false, true, 3, K_INVALID_ENUM_CACHE_SENTINEL),
            KeysFastPath::DictionaryElements
        );
        assert_eq!(
            keys_fast_path_of(true, false, false, false, K_INVALID_ENUM_CACHE_SENTINEL, K_INVALID_ENUM_CACHE_SENTINEL),
            KeysFastPath::UninitializedEnumLength
        );
    }

    /// Проверяет маршрут GetOwnKeysWithUninitializedEnumLength.
    #[test]
    fn uninitialized_enum_length_routing() {
        assert_eq!(
            uninitialized_enum_length_path_of(true, 3),
            UninitializedEnumPath::FallbackToElements
        );
        assert_eq!(
            uninitialized_enum_length_path_of(false, 0),
            UninitializedEnumPath::EmptyOwnKeys
        );
        assert_eq!(
            uninitialized_enum_length_path_of(false, 3),
            UninitializedEnumPath::InitializeCache
        );
    }

    /// Проверяет маршрут GetFastEnumPropertyKeys.
    #[test]
    fn fast_enum_property_keys_routing() {
        assert_eq!(
            fast_enum_property_keys_path_of(3, 5, 3, true, K_INVALID_ENUM_CACHE_SENTINEL),
            FastEnumPropertyKeysPath::CacheHit
        );
        assert_eq!(
            fast_enum_property_keys_path_of(K_INVALID_ENUM_CACHE_SENTINEL, 5, 4, true, K_INVALID_ENUM_CACHE_SENTINEL),
            FastEnumPropertyKeysPath::SharedCacheHit { set_enum_length: true }
        );
        assert_eq!(
            fast_enum_property_keys_path_of(K_INVALID_ENUM_CACHE_SENTINEL, 5, 4, false, K_INVALID_ENUM_CACHE_SENTINEL),
            FastEnumPropertyKeysPath::SharedCacheHit { set_enum_length: false }
        );
        assert_eq!(
            fast_enum_property_keys_path_of(K_INVALID_ENUM_CACHE_SENTINEL, 5, 6, true, K_INVALID_ENUM_CACHE_SENTINEL),
            FastEnumPropertyKeysPath::Initialize
        );
    }

    /// Проверяет DCHECK-паники валидного enum length (не simple, длина кэша, равенство перечислимым).
    #[test]
    #[should_panic]
    fn valid_enum_length_requires_simple_properties() {
        let _ = fast_enum_property_keys_path_of(3, 5, 3, false, K_INVALID_ENUM_CACHE_SENTINEL);
    }

    /// Длина кэша меньше enum length падает по DCHECK оригинала.
    #[test]
    #[should_panic]
    fn valid_enum_length_exceeds_cache() {
        let _ = fast_enum_property_keys_path_of(6, 5, 6, true, K_INVALID_ENUM_CACHE_SENTINEL);
    }

    /// Enum length не равен числу перечислимых падает по DCHECK оригинала.
    #[test]
    #[should_panic]
    fn valid_enum_length_must_equal_enumerable() {
        let _ = fast_enum_property_keys_path_of(3, 5, 4, true, K_INVALID_ENUM_CACHE_SENTINEL);
    }

    /// Проверяет флаг simple enum получателя и длину ReduceFixedArrayTo.
    #[test]
    fn simple_enum_and_reduced_length() {
        assert!(!is_receiver_simple_enum_of(K_INVALID_ENUM_CACHE_SENTINEL, K_INVALID_ENUM_CACHE_SENTINEL));
        assert!(is_receiver_simple_enum_of(3, K_INVALID_ENUM_CACHE_SENTINEL));
        assert_eq!(reduced_keys_length_of(4), 4);
    }
}
