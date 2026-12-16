//! Extension-слот `JSArrayBuffer` и views-семантика из
//! `js-array-buffer-inl.h` эталона R0 без pointer compression
//! (вынесено из array_buffer_extension.rs по пределу 600 строк;
//! реэкспорт оттуда). Extension — plain адресное слово relaxed
//! load/store/swap; detach key определяется предикатом IsCell
//! вызывающего map-слоя.

use super::js_array_buffer::{set_views_or_detach_key, views_or_detach_key_of, K_JAB_EXTENSION_OFFSET};
use super::smi::from_int;
use super::tagged::{JSArrayBuffer, MaybeObject, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Адрес extension-слота JSArrayBuffer без тега объекта.
///
/// Вход: `buffer`. Выход: адрес слота слова.
/// Зависимости: нет. Побочные эффекты: нет.
const fn extension_slot_address(buffer: Tagged<JSArrayBuffer>) -> usize {
    buffer.ptr().wrapping_sub(K_HEAP_OBJECT_TAG) + K_JAB_EXTENSION_OFFSET
}

/// Атомарное представление extension-слота.
///
/// Вход: `buffer`. Выход: ссылка на AtomicUsize слота.
/// Зависимости: [`extension_slot_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBuffer; требование безопасности.
unsafe fn extension_atomic<'a>(buffer: Tagged<JSArrayBuffer>) -> &'a AtomicUsize {
    // SAFETY: контракт помощника — валидное выровненное поле слота.
    unsafe {
        &*(extension_slot_address(buffer) as *const AtomicUsize)
    }
}

/// Relaxed-чтение extension-слова (extension() эталона без compression).
///
/// Вход: `buffer`. Выход: слово расширения.
/// Зависимости: [`extension_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBuffer; требование безопасности.
pub unsafe fn extension_relaxed_load(buffer: Tagged<JSArrayBuffer>) -> usize {
    // SAFETY: контракт функции — валидный JSArrayBuffer.
    unsafe {
        extension_atomic(buffer).load(Ordering::Relaxed)
    }
}

/// Relaxed-запись extension-слова (set_extension эталона без compression;
/// разрешение таблицей и WriteBarrierForArrayBufferExtension — слои песочницы/кучи).
///
/// Вход: `buffer`; `word`. Выход: нет.
/// Зависимости: [`extension_atomic`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
pub unsafe fn extension_relaxed_store(buffer: Tagged<JSArrayBuffer>, word: usize) {
    // SAFETY: контракт функции — валидный изменяемый JSArrayBuffer.
    unsafe {
        extension_atomic(buffer).store(word, Ordering::Relaxed);
    }
}

/// Инициализирует extension-слот нулём relaxed-записью (init_extension эталона).
///
/// Вход: `buffer`. Выход: нет.
/// Зависимости: [`extension_relaxed_store`]. Побочные эффекты: записывает слот.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
pub unsafe fn init_extension(buffer: Tagged<JSArrayBuffer>) {
    // SAFETY: контракт функции — валидный изменяемый JSArrayBuffer.
    unsafe {
        extension_relaxed_store(buffer, 0);
    }
}

/// Извлекает extension-слово атомарным обменом с нулём
/// (extract_extension эталона без compression: Relaxed_Swap).
///
/// Вход: `buffer`. Выход: прежнее слово расширения.
/// Зависимости: [`extension_atomic`]. Побочные эффекты: записывает ноль.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
pub unsafe fn extract_extension(buffer: Tagged<JSArrayBuffer>) -> usize {
    // SAFETY: контракт функции — валидный изменяемый JSArrayBuffer.
    unsafe {
        extension_atomic(buffer).swap(0, Ordering::Relaxed)
    }
}

/// Задан ли detach key: значение сильное и предикат IsCell вызывающего
/// map-слоя истинна (has_detach_key эталона; сгенерированные instance
/// type проверка IsCell передана предикатом вызывающего).
///
/// Вход: `buffer`; `is_cell`. Выход: признак detach key.
/// Зависимости: [`views_or_detach_key_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBuffer; требование безопасности.
pub unsafe fn has_detach_key_of<B: Fn(Tagged<Object>) -> bool>(buffer: Tagged<JSArrayBuffer>, is_cell: B) -> bool {
    // SAFETY: контракт функции — валидный JSArrayBuffer.
    unsafe {
        let value = views_or_detach_key_of(buffer);
        value.ptr() & 0b11 == 0b01 && value.ptr() != 0 && is_cell(value.unchecked_cast::<Object>())
    }
}

/// Views-значение буфера: при detach key возвращается kManyViews (Smi 1),
/// иначе сырое views_or_detach_key (views() эталона).
///
/// Вход: `buffer`; `is_cell`. Выход: views объединением.
/// Зависимости: [`has_detach_key_of`], [`views_or_detach_key_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBuffer; требование безопасности.
pub unsafe fn views_of<B: Fn(Tagged<Object>) -> bool>(buffer: Tagged<JSArrayBuffer>, is_cell: B) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный JSArrayBuffer.
    unsafe {
        if has_detach_key_of(buffer, is_cell) {
            Tagged::from_raw(from_int(1).ptr())
        } else {
            views_or_detach_key_of(buffer)
        }
    }
}

/// Detach key как Cell-значение при заданном предикате (detach_key эталона).
///
/// Вход: `buffer`; `is_cell`. Выход: значение detach key.
/// Зависимости: [`views_or_detach_key_of`], [`has_detach_key_of`].
/// Побочные эффекты: паника без detach key.
///
/// # Safety
/// Объект обязан быть валидным JSArrayBuffer; требование безопасности.
pub unsafe fn detach_key_of<B: Fn(Tagged<Object>) -> bool>(buffer: Tagged<JSArrayBuffer>, is_cell: B) -> Tagged<MaybeObject> {
    // SAFETY: контракт функции — валидный JSArrayBuffer.
    unsafe {
        assert!(has_detach_key_of(buffer, is_cell), "detach key отсутствует");
        views_or_detach_key_of(buffer)
    }
}

/// Устанавливает views с проверками эталона: detach key отсутствует,
/// значение слабое (младшие биты 11) либо kNoView/kManyViews Smi.
///
/// Вход: `buffer`; `value`; `mode`; `barrier`; `is_cell`. Выход: нет.
/// Зависимости: [`has_detach_key_of`], [`set_views_or_detach_key`].
/// Побочные эффекты: записывает слот и вызывает барьер; паника при нарушении.
///
/// # Safety
/// Объект обязан быть валидным изменяемым JSArrayBuffer; требование безопасности.
pub unsafe fn set_views_of<B: WriteBarrierHook, C: Fn(Tagged<Object>) -> bool>(
    buffer: Tagged<JSArrayBuffer>,
    value: Tagged<MaybeObject>,
    mode: WriteBarrierMode,
    barrier: &mut B,
    is_cell: C,
) {
    // SAFETY: контракт функции — валидный изменяемый JSArrayBuffer.
    unsafe {
        assert!(!has_detach_key_of(buffer, is_cell), "set_views при заданном detach key запрещён");
        let is_no_or_many = value.ptr() == from_int(0).ptr() || value.ptr() == from_int(1).ptr();
        assert!(
            value.ptr() & 0b11 == 0b11 || is_no_or_many,
            "set_views требует слабое значение либо kNoView/kManyViews"
        );
        set_views_or_detach_key(buffer, value, mode, barrier);
    }
}

