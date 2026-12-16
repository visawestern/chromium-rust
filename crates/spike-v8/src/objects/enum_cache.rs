//! Решение `DescriptorArray::InitializeOrChangeEnumCache` и
//! `ClearEnumCache` (objects.cc) эталона R0 поверх уже портированных
//! слотов EnumCache (descriptor_array_header).
//!
//! Вход: текущее слово enum cache дескрипторов, пустой кэш корней,
//! ключи/индексы и режим барьера вызывающего слоя.
//! Выход: действие Initialize (фабрика) или Change (запись полей).
//! Зависимости: [`super::descriptor_array_header`] слоты и сеттеры.
//! Побочные эффекты: записывает поля кэша или слот дескрипторов.
//! Безопасности: unsafe функции требуют валидные объекты; см. SAFETY.


use super::descriptor_array_header::{set_enum_cache, set_enum_cache_indices, set_enum_cache_keys};
use super::tagged::{DescriptorArray, EnumCache, FixedArray, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};

/// Действие InitializeOrChangeEnumCache эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumCacheAction {
    /// Кэш пуст: фабрика создаёт NewEnumCache(keys, indices) и пишет слот.
    Initialize,
    /// Кэш существует: записать keys и indices в его поля.
    Change,
}

/// Решение эталона: пустой кэш инициализируется, иначе изменяется.
///
/// Вход: `current_cache`; `empty_enum_cache`. Выход: действие.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn enum_cache_action_of(current_cache: Tagged<EnumCache>, empty_enum_cache: Tagged<EnumCache>) -> EnumCacheAction {
    if current_cache.ptr() == empty_enum_cache.ptr() {
        EnumCacheAction::Initialize
    } else {
        EnumCacheAction::Change
    }
}

/// Изменяет существующий кэш записью keys/indices (else-ветка эталона);
/// при Initialize ничего не пишет и возвращает false (фабричный слой).
///
/// Вход: `action`; `enum_cache`; `keys`; `indices`; `mode`; `barrier`.
/// Выход: была ли запись.
/// Зависимости: [`set_enum_cache_keys`], [`set_enum_cache_indices`].
/// Побочные эффекты: записывает поля кэша при Change.
///
/// # Safety
/// Кэш и массивы обязаны быть валидными объектами кучи; требование безопасности.
pub unsafe fn change_enum_cache_of<B: WriteBarrierHook>(
    action: EnumCacheAction,
    enum_cache: Tagged<EnumCache>,
    keys: Tagged<FixedArray>,
    indices: Tagged<FixedArray>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) -> bool {
    match action {
        EnumCacheAction::Initialize => false,
        EnumCacheAction::Change => {
            // SAFETY: контракт функции — валидные объекты вызывающего.
            unsafe {
                set_enum_cache_keys(enum_cache, keys, mode, barrier);
                set_enum_cache_indices(enum_cache, indices, mode, barrier);
            }
            true
        }
    }
}

/// ClearEnumCache эталона: слот дескрипторов становится пустым кэшем.
///
/// Вход: `descriptors`; `empty_enum_cache`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`set_enum_cache`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Дескрипторы и кэш обязаны быть валидными объектами кучи; требование безопасности.
pub unsafe fn clear_enum_cache_of<B: WriteBarrierHook>(
    descriptors: Tagged<DescriptorArray>,
    empty_enum_cache: Tagged<EnumCache>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидные объекты вызывающего.
    unsafe {
        set_enum_cache(descriptors, empty_enum_cache, mode, barrier);
    }
}

#[cfg(test)]
mod tests {
    use super::super::descriptor_array_header::{
        enum_cache, enum_cache_indices, enum_cache_keys, set_enum_cache,
    };
    use super::super::enum_cache::*;
    use super::super::tagged::{DescriptorArray, EnumCache, FixedArray, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы фаз: дескрипторы (64), enum cache (24), массивы ключей/индексов (32).
    #[repr(align(8))]
    struct DescriptorBuffer([u8; 64]);
    #[repr(align(8))]
    struct EnumCacheBuffer([u8; 24]);
    #[repr(align(8))]
    struct ArrayBuffer([u8; 32]);

    /// Проверяет решение инициализации/изменения кэша.
    #[test]
    fn action_decision() {
        let mut empty_buf = EnumCacheBuffer([0u8; 24]);
        let mut cache_buf = EnumCacheBuffer([0u8; 24]);
        let empty = Tagged::<EnumCache>::from_heap_address(std::ptr::addr_of_mut!(empty_buf.0) as usize);
        let cache = Tagged::<EnumCache>::from_heap_address(std::ptr::addr_of_mut!(cache_buf.0) as usize);
        assert_eq!(enum_cache_action_of(empty, empty), EnumCacheAction::Initialize);
        assert_eq!(enum_cache_action_of(cache, empty), EnumCacheAction::Change);
    }

    /// Проверяет запись ключей/индексов в существующий кэш и пропуск при Initialize.
    #[test]
    fn change_writes_existing_cache() {
        let mut cache_buf = EnumCacheBuffer([0u8; 24]);
        let mut keys_buf = ArrayBuffer([0u8; 32]);
        let mut indices_buf = ArrayBuffer([0u8; 32]);
        let cache = Tagged::<EnumCache>::from_heap_address(std::ptr::addr_of_mut!(cache_buf.0) as usize);
        let keys = Tagged::<FixedArray>::from_heap_address(std::ptr::addr_of_mut!(keys_buf.0) as usize);
        let indices = Tagged::<FixedArray>::from_heap_address(std::ptr::addr_of_mut!(indices_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объекты внутри валидных буферов теста.
        unsafe {
            assert!(change_enum_cache_of(
                EnumCacheAction::Change,
                cache,
                keys,
                indices,
                WriteBarrierMode::UpdateWriteBarrier,
                &mut barrier,
            ));
            assert_eq!(enum_cache_keys(cache), keys);
            assert_eq!(enum_cache_indices(cache), indices);
            assert!(barrier.calls >= 2);
            // Initialize не пишет поля: это фабричный слой.
            assert!(!change_enum_cache_of(
                EnumCacheAction::Initialize,
                cache,
                keys,
                keys,
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            ));
            assert_eq!(enum_cache_indices(cache), indices);
        }
    }

    /// Проверяет очистку кэша дескрипторов.
    #[test]
    fn clear_sets_empty_cache() {
        let mut desc_buf = DescriptorBuffer([0u8; 64]);
        let mut cache_buf = EnumCacheBuffer([0u8; 24]);
        let mut empty_buf = EnumCacheBuffer([0u8; 24]);
        let descriptors = Tagged::<DescriptorArray>::from_heap_address(std::ptr::addr_of_mut!(desc_buf.0) as usize);
        let cache = Tagged::<EnumCache>::from_heap_address(std::ptr::addr_of_mut!(cache_buf.0) as usize);
        let empty = Tagged::<EnumCache>::from_heap_address(std::ptr::addr_of_mut!(empty_buf.0) as usize);
        // SAFETY: объекты внутри валидных буферов теста.
        unsafe {
            set_enum_cache(descriptors, cache, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(enum_cache(descriptors), cache);
            clear_enum_cache_of(descriptors, empty, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(enum_cache(descriptors), empty);
        }
    }
}
