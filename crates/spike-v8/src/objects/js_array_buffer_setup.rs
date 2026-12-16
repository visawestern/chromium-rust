//! Чистые примитивы `JSArrayBuffer::Setup`, `Detach` и
//! `MakeImmutable` из `objects/js-array-buffer.cc` эталона R0
//! без isolate/heap-слоёв.
//!
//! Setup: clear_padding, init_extension, views запись, сброс
//! bit_field, shared/resizable флаги, detachable = !shared;
//! без backing store — пустой backing word и нулевые длины;
//! с backing store — DCHECK-проверки оригинала как assert
//! (shared/resizable совпадение с wasm-исключением, wasm
//! непуст, пустой backing на пустом указателе), GSAB byte_len 0
//! при shared+resizable, max по resizable, wasm снимает detachable.
//! Native extension allocation и embedder-field zeroing beyond
//! header — слои кучи/JSAPIObject. Detach: key-mismatch и
//! immutable ошибки оригинала как typed errors, already-detached
//! ранний успех, не-detachable no-op без force, DetachInternal
//! чистые записи (extract extension slot, was_detached release,
//! backing word 0, byte_length 0) с извлечённым словом расширения
//! в исходе; views detach и detach callback — слои исполнения.


pub use super::array_buffer_views::{
    detach_key_of, extract_extension, extension_relaxed_load, extension_relaxed_store, has_detach_key_of, init_extension,
};

use super::backing_store::BackingStoreState;
use super::cell::value as cell_value;
use super::js_array_buffer::{
    byte_length_of, is_detachable_of, is_immutable_of, max_byte_length_of, padding_of, set_bit_field, set_byte_length,
    set_is_detachable, set_is_immutable, set_is_resizable_by_js, set_is_shared, set_max_byte_length, was_detached_of,
    ImmutableFlag, K_JAB_BIT_FIELD_OFFSET, ResizableFlag, SharedFlag, WasDetachedBit,
};
use super::tagged::{JSArrayBuffer, MaybeObject, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use std::sync::atomic::{AtomicU32, Ordering};

/// Максимум byte_length без sandbox на 64-битной цели
/// (kMaxByteLength = kMaxSafeInteger = 2^53 − 1 в эталоне).
pub const K_MAX_BYTE_LENGTH_NO_SANDBOX: usize = (1usize << 53) - 1;

/// Параметры Setup: флаги, опциональный backing store вызывающего
/// слоя кучи, слово созданного им native extension и views-слот.
pub struct SetupParams<'a, B: WriteBarrierHook> {
    /// Shared ли буфер.
    pub shared: SharedFlag,
    /// Resizable ли буфер адресуемым JS-кодом.
    pub resizable: ResizableFlag,
    /// Backing store вызывающего слоя или None для пустого буфера.
    pub backing: Option<&'a BackingStoreState>,
    /// Слово созданного вызывающим native extension (0 без backing).
    pub extension_word: usize,
    /// Начальное views_or_detach_key значение.
    pub views: Tagged<MaybeObject>,
    /// Режим барьера записи views.
    pub views_mode: WriteBarrierMode,
    /// Хук барьеров записи views.
    pub barrier: &'a mut B,
}

/// Параметры Detach без isolate: force-флаг Wasm, maybe_key вызывающего,
/// undefined корня и предикат IsCell map-слоя.
pub struct DetachParams<'a, C: Fn(Tagged<Object>) -> bool> {
    /// Принудительный detach для Wasm-памяти.
    pub force_for_wasm_memory: bool,
    /// Ключ вызывающего или None при отсутствии аргумента.
    pub maybe_key: Option<Tagged<Object>>,
    /// Undefined значение корневого слоя.
    pub undefined: Tagged<Object>,
    /// Предикат IsCell map-слоя вызывающего.
    pub is_cell: &'a C,
}

/// Исход успешного Detach примитива.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetachOutcome {
    /// Буфер отсоединён; извлечено слово extension.
    Detached { extracted_extension_word: usize },
    /// Буфер уже был detached — ранний успех оригинала.
    AlreadyDetached,
    /// Не detachable и без force — no-op оригинала.
    NotDetachable,
}

/// Ошибка Detach примитива по THROW_NEW_ERROR веткам оригинала.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetachError {
    /// Ключ detach не совпал.
    KeyMismatch,
    /// Буфер immutable.
    Immutable,
}

/// Исход MakeImmutable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MakeImmutableOutcome {
    /// Флаг установлен в этом вызове.
    MadeImmutable,
    /// Уже был immutable — ранний выход оригинала.
    AlreadyImmutable,
}

/// Записывает was_detached бит release-записью атомарно
/// (set_was_detached с ReleaseStoreTag эталона в DetachInternal).
///
/// Вход: `buffer`; `value`. Выход: нет.
/// Зависимости: [`bit_field_of`]. Побочные эффекты: записывает флаги.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
unsafe fn set_was_detached_release(buffer: Tagged<JSArrayBuffer>, value: bool) {
    // SAFETY: контракт помощника — валидный изменяемый JSArrayBuffer.
    unsafe {
        let atomic = &*((buffer.ptr().wrapping_sub(K_HEAP_OBJECT_TAG) + K_JAB_BIT_FIELD_OFFSET) as *const AtomicU32);
        let bits = atomic.load(Ordering::Relaxed);
        atomic.store(WasDetachedBit::update(bits, value), Ordering::Release);
    }
}

/// Инициализирует поля JSArrayBuffer как Setup эталона без
/// isolate/heap-аллокаций: backing и extension предоставляет
/// вызывающий слой кучи параметрами.
///
/// Вход: `buffer`; `params`. Выход: нет.
/// Зависимости: флаговые сеттеры полей, [`init_extension`], [`extension_relaxed_store`].
/// Побочные эффекты: записывает заголовок; паника при нарушении DCHECK-инвариантов оригинала.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; backing обязан соответствовать флагам; требование безопасности.
pub unsafe fn setup_array_buffer<B: WriteBarrierHook>(buffer: Tagged<JSArrayBuffer>, params: SetupParams<'_, B>) {
    let SetupParams {
        shared,
        resizable,
        backing,
        extension_word,
        views,
        views_mode,
        barrier,
    } = params;
    // SAFETY: контракт функции — валидный изменяемый JSArrayBuffer.
    unsafe {
        super::js_array_buffer::set_padding(buffer, 0);
        init_extension(buffer);
        super::js_array_buffer::set_views_or_detach_key(buffer, views, views_mode, barrier);
        set_bit_field(buffer, 0);
        set_is_shared(buffer, shared);
        set_is_resizable_by_js(buffer, resizable);
        set_is_detachable(buffer, !shared.value());
        match backing {
            None => {
                super::js_array_buffer::set_backing_store_word(buffer, 0);
                set_byte_length(buffer, 0);
                set_max_byte_length(buffer, 0);
            }
            Some(store) => {
                assert_eq!(store.is_shared(), shared, "Setup: shared не совпал с backing store");
                assert!(
                    store.is_resizable_by_js() == resizable
                        || (store.is_wasm_memory() && shared.value()),
                    "Setup: resizable не совпал с backing store"
                );
                if !store.is_wasm_memory() && !store.is_resizable_by_js().value() {
                    assert_eq!(
                        store.byte_length(),
                        store.max_byte_length(),
                        "Setup: фиксированный backing store обязан иметь length == max"
                    );
                }
                if store.is_wasm_memory() {
                    assert!(!store.is_empty(), "Setup: wasm backing store обязан быть непустым");
                }
                if store.buffer_start() == 0 {
                    assert!(store.is_empty(), "Setup: нулевой backing pointer только у пустого store");
                }
                assert!(
                    store.byte_length() <= K_MAX_BYTE_LENGTH_NO_SANDBOX,
                    "Setup: byte_length сверх kMaxByteLength"
                );
                super::js_array_buffer::set_backing_store_word(buffer, store.buffer_start());
                let byte_len = if shared.value() && resizable.value() {
                    0
                } else {
                    store.byte_length()
                };
                set_byte_length(buffer, byte_len);
                let max_byte_len = if resizable.value() {
                    store.max_byte_length()
                } else {
                    store.byte_length()
                };
                set_max_byte_length(buffer, max_byte_len);
                if store.is_wasm_memory() {
                    set_is_detachable(buffer, false);
                }
                extension_relaxed_store(buffer, extension_word);
            }
        }
        let _ = (byte_length_of(buffer), max_byte_length_of(buffer), padding_of(buffer));
    }
}

/// Чистый примитив Detach эталона без isolate/heap:
/// key/immutable проверки, ранние no-op исходы и записи
/// DetachInternal (extract extension, was_detached release,
/// backing word 0, byte_length 0).
///
/// Вход: `buffer`; `params`; `strict_equals` — Object::StrictEquals вызывающего.
/// Выход: исход или ошибка. Зависимости: [`has_detach_key_of`], [`extract_extension`].
/// Побочные эффекты: записывает заголовок при Detached.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
pub unsafe fn detach_array_buffer<C: Fn(Tagged<Object>) -> bool, E: Fn(Tagged<Object>, Tagged<Object>) -> bool>(
    buffer: Tagged<JSArrayBuffer>,
    params: DetachParams<'_, C>,
    strict_equals: &E,
) -> Result<DetachOutcome, DetachError> {
    // SAFETY: контракт функции — валидный изменяемый JSArrayBuffer.
    unsafe {
        let DetachParams {
            force_for_wasm_memory,
            maybe_key,
            undefined,
            is_cell,
        } = params;
        let has_key = has_detach_key_of(buffer, is_cell);
        let key_mismatch = if has_key {
            let key_value = {
                let cell_word = detach_key_of(buffer, is_cell);
                cell_value(cell_word.unchecked_cast::<super::tagged::Cell>())
            };
            match maybe_key {
                None => true,
                Some(candidate) => !strict_equals(candidate, key_value),
            }
        } else {
            matches!(maybe_key, Some(candidate) if candidate.ptr() != undefined.ptr())
        };
        if key_mismatch {
            return Err(DetachError::KeyMismatch);
        }
        if is_immutable_of(buffer) {
            return Err(DetachError::Immutable);
        }
        if was_detached_of(buffer) {
            return Ok(DetachOutcome::AlreadyDetached);
        }
        if !force_for_wasm_memory && !is_detachable_of(buffer) {
            return Ok(DetachOutcome::NotDetachable);
        }
        let extracted = extract_extension(buffer);
        set_was_detached_release(buffer, true);
        super::js_array_buffer::set_backing_store_word(buffer, 0);
        set_byte_length(buffer, 0);
        Ok(DetachOutcome::Detached {
            extracted_extension_word: extracted,
        })
    }
}

/// Делает буфер immutable как MakeImmutable эталона без isolate:
/// уже immutable — ранний выход, was_detached — паника DCHECK оригинала,
/// backing store вызывающего получает immutable флаг при заданном.
///
/// Вход: `buffer`; `backing` опционально. Выход: исход.
/// Зависимости: [`is_immutable_of`], [`set_is_immutable`].
/// Побочные эффекты: записывает флаги буфера и backing store; паника у detached.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
pub unsafe fn make_immutable(buffer: Tagged<JSArrayBuffer>, backing: Option<&BackingStoreState>) -> MakeImmutableOutcome {
    // SAFETY: контракт функции — валидный изменяемый JSArrayBuffer.
    unsafe {
        if is_immutable_of(buffer) {
            return MakeImmutableOutcome::AlreadyImmutable;
        }
        assert!(!was_detached_of(buffer), "MakeImmutable: detached буфер");
        set_is_immutable(buffer, ImmutableFlag::Immutable);
        if let Some(store) = backing {
            store.set_is_immutable(true);
        }
        MakeImmutableOutcome::MadeImmutable
    }
}

#[cfg(test)]
mod tests {
    use super::super::backing_store::{BackingStoreState, WasmMemoryFlag};
    use super::super::cell::value as cell_value;
    use super::super::js_array_buffer::*;
    use super::super::js_array_buffer_setup::*;
    use super::super::tagged::{Cell, JSArrayBuffer, MaybeObject, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер JSArrayBuffer (72) и Cell (16).
    #[repr(align(8))]
    struct Buffer72([u8; 72]);
    #[repr(align(8))]
    struct CellBuffer([u8; 16]);

    /// Проверяет Setup с backing store и без него.
    #[test]
    fn setup_with_and_without_backing_store() {
        assert_eq!(K_MAX_BYTE_LENGTH_NO_SANDBOX, (1usize << 53) - 1);
        let mut buf = Buffer72([0u8; 72]);
        let buffer = Tagged::<JSArrayBuffer>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        let backing = BackingStoreState::new(
            0x5000_0000,
            100,
            200,
            200,
            SharedFlag::NotShared,
            ResizableFlag::Resizable,
            ImmutableFlag::NotImmutable,
            WasmMemoryFlag::NotWasm,
            false,
            false,
            false,
            1,
        );
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            setup_array_buffer(
                buffer,
                SetupParams {
                    shared: SharedFlag::NotShared,
                    resizable: ResizableFlag::Resizable,
                    backing: Some(&backing),
                    extension_word: 0x6000_0000,
                    views: Tagged::<MaybeObject>::from_raw(from_int_for_test(0)),
                    views_mode: WriteBarrierMode::UpdateWriteBarrier,
                    barrier: &mut barrier,
                },
            );
            assert!(barrier.calls >= 1);
            assert_eq!(byte_length_of(buffer), 100);
            assert_eq!(max_byte_length_of(buffer), 200);
            assert_eq!(backing_store_word(buffer), 0x5000_0000);
            assert_eq!(extension_relaxed_load(buffer), 0x6000_0000);
            assert!(is_detachable_of(buffer));
            assert!(!was_detached_of(buffer));
            // Без backing store: длины нули, backing-слово ноль, detachable по shared.
            setup_array_buffer(
                buffer,
                SetupParams {
                    shared: SharedFlag::Shared,
                    resizable: ResizableFlag::NotResizable,
                    backing: None,
                    extension_word: 0,
                    views: Tagged::<MaybeObject>::from_raw(from_int_for_test(0)),
                    views_mode: WriteBarrierMode::SkipWriteBarrier,
                    barrier: &mut NoWriteBarrier,
                },
            );
            assert_eq!(byte_length_of(buffer), 0);
            assert_eq!(max_byte_length_of(buffer), 0);
            assert_eq!(backing_store_word(buffer), 0);
            assert_eq!(is_shared_of(buffer), SharedFlag::Shared);
            assert!(!is_detachable_of(buffer));
            assert_eq!(extension_relaxed_load(buffer), 0);
        }
    }

    /// Проверяет GSAB-инвариант byte_len = 0 и wasm detachable=false.
    #[test]
    fn setup_gsab_and_wasm_rules() {
        let mut buf = Buffer72([0u8; 72]);
        let buffer = Tagged::<JSArrayBuffer>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let backing = BackingStoreState::new(
            0x5000_1000,
            64,
            128,
            128,
            SharedFlag::Shared,
            ResizableFlag::Resizable,
            ImmutableFlag::NotImmutable,
            WasmMemoryFlag::WasmMemory32,
            false,
            false,
            false,
            2,
        );
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            setup_array_buffer(
                buffer,
                SetupParams {
                    shared: SharedFlag::Shared,
                    resizable: ResizableFlag::Resizable,
                    backing: Some(&backing),
                    extension_word: 0x6000_1000,
                    views: Tagged::<MaybeObject>::from_raw(from_int_for_test(0)),
                    views_mode: WriteBarrierMode::SkipWriteBarrier,
                    barrier: &mut NoWriteBarrier,
                },
            );
            assert_eq!(byte_length_of(buffer), 0);
            assert_eq!(max_byte_length_of(buffer), 128);
            assert!(!is_detachable_of(buffer));
        }
    }

    /// Проверяет Detach исходы: успешный, уже detached, не detachable, immutable и ключ.
    #[test]
    fn detach_outcomes() {
        let mut buf = Buffer72([0u8; 72]);
        let mut cell_buf = CellBuffer([0u8; 16]);
        let buffer = Tagged::<JSArrayBuffer>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let cell = Tagged::<Cell>::from_heap_address(std::ptr::addr_of_mut!(cell_buf.0) as usize);
        let undefined = Tagged::<Object>::from_raw(0x4d01);
        let key = Tagged::<Object>::from_raw(0x4d01);
        let backing = BackingStoreState::new(
            0x5000_2000,
            10,
            10,
            10,
            SharedFlag::NotShared,
            ResizableFlag::NotResizable,
            ImmutableFlag::NotImmutable,
            WasmMemoryFlag::NotWasm,
            false,
            false,
            false,
            3,
        );
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            setup_array_buffer(
                buffer,
                SetupParams {
                    shared: SharedFlag::NotShared,
                    resizable: ResizableFlag::NotResizable,
                    backing: Some(&backing),
                    extension_word: 0x6000_2000,
                    views: Tagged::<MaybeObject>::from_raw(from_int_for_test(0)),
                    views_mode: WriteBarrierMode::SkipWriteBarrier,
                    barrier: &mut NoWriteBarrier,
                },
            );
            super::super::cell::set_value(cell, key, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(cell_value(cell), key);
            // Ключ задан, maybe_key не совпал — ошибка mismatched.
            set_views_or_detach_key(buffer, cell.unchecked_cast::<MaybeObject>(), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            let no_cell = |_value: Tagged<Object>| false;
            let is_cell = |value: Tagged<Object>| value.ptr() == cell.ptr();
            let wrong_key = Tagged::<Object>::from_raw(0x4d05);
            assert_eq!(
                detach_array_buffer(buffer, DetachParams {
                    force_for_wasm_memory: false,
                    maybe_key: Some(wrong_key),
                    undefined,
                    is_cell: &is_cell,
                }, &|a, b| a.ptr() == b.ptr()),
                Err(DetachError::KeyMismatch)
            );
            // Совпавший ключ — успешный detach с extraction extension.
            assert_eq!(
                detach_array_buffer(buffer, DetachParams {
                    force_for_wasm_memory: false,
                    maybe_key: Some(key),
                    undefined,
                    is_cell: &is_cell,
                }, &|a, b| a.ptr() == b.ptr()),
                Ok(DetachOutcome::Detached { extracted_extension_word: 0x6000_2000 })
            );
            assert!(was_detached_of(buffer));
            assert_eq!(byte_length_of(buffer), 0);
            assert_eq!(backing_store_word(buffer), 0);
            assert_eq!(extension_relaxed_load(buffer), 0);
            // Повторный detach уже detached — успех без изменений.
            assert_eq!(
                detach_array_buffer(buffer, DetachParams {
                    force_for_wasm_memory: false,
                    maybe_key: Some(key),
                    undefined,
                    is_cell: &is_cell,
                }, &|a, b| a.ptr() == b.ptr()),
                Ok(DetachOutcome::AlreadyDetached)
            );
            let _ = no_cell;
            let _ = views_or_detach_key_of(buffer);
        }
    }

    /// Проверяет MakeImmutable и не-detachable путь.
    #[test]
    fn make_immutable_and_not_detachable() {
        let mut buf = Buffer72([0u8; 72]);
        let buffer = Tagged::<JSArrayBuffer>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let undefined = Tagged::<Object>::from_raw(0x4d21);
        let no_cell = |_value: Tagged<Object>| false;
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            setup_array_buffer(
                buffer,
                SetupParams {
                    shared: SharedFlag::Shared,
                    resizable: ResizableFlag::NotResizable,
                    backing: None,
                    extension_word: 0,
                    views: Tagged::<MaybeObject>::from_raw(from_int_for_test(0)),
                    views_mode: WriteBarrierMode::SkipWriteBarrier,
                    barrier: &mut NoWriteBarrier,
                },
            );
            // Shared буфер не detachable: обычный detach — no-op успех.
            assert_eq!(
                detach_array_buffer(buffer, DetachParams {
                    force_for_wasm_memory: false,
                    maybe_key: None,
                    undefined,
                    is_cell: &no_cell,
                }, &|a, b| a.ptr() == b.ptr()),
                Ok(DetachOutcome::NotDetachable)
            );
            assert!(!was_detached_of(buffer));
            let backing = BackingStoreState::empty(SharedFlag::Shared);
            assert_eq!(make_immutable(buffer, Some(&backing)), MakeImmutableOutcome::MadeImmutable);
            assert!(is_immutable_of(buffer));
            assert_eq!(backing.is_immutable(), ImmutableFlag::Immutable);
            assert_eq!(make_immutable(buffer, None), MakeImmutableOutcome::AlreadyImmutable);
            // Immutable detach — ошибка оригинала.
            assert_eq!(
                detach_array_buffer(buffer, DetachParams {
                    force_for_wasm_memory: true,
                    maybe_key: None,
                    undefined,
                    is_cell: &no_cell,
                }, &|a, b| a.ptr() == b.ptr()),
                Err(DetachError::Immutable)
            );
        }
    }

    /// Smi-кодирование для фикстур views (0/1).
    ///
    /// Вход: `value`. Выход: адрес Smi.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn from_int_for_test(value: i32) -> usize {
        ((value as i64) << 32) as usize
    }
}
