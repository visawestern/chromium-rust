//! Чистые примитивы `JSTypedArray::MarkDetached` и
//! `JSArrayBuffer::TryDetachViews` из `objects/js-array-buffer.cc`
//! эталона R0 без isolate/MapUpdater-слоёв.
//!
//! MarkDetached оригинала: DCHECK !is_on_heap, миграция map через
//! MapUpdater (ChangeInstanceType kTypedArrayDetaching +
//! MigrateToMap — слой Map-updater вызывающего), обнуление
//! raw_length и raw_byte_length вида. Здесь портирована только
//! проверка on-heap и запись полей; миграция карты — параметр
//! вызывающего слоя исходом FieldsMarked.
//! TryDetachViews: без track-флага — false; kNoView — true;
//! kManyViews (включая detach-key ветку views()) — false;
//! не-weak значение (cleared/strong/smi вне sentinel) — true;
//! единственный weak JSTypedArray (предикат вызывающего map-слоя
//! по нормализованному strong-указателю) отмечается detached и
//! views сбрасываются в kNoView; прочие weak — сдача в kManyViews.


use super::array_buffer_views::{set_views_of, views_of};
use super::js_array_buffer::{byte_length_of_view, is_on_heap_of, length_of_typed_array, set_byte_length_of_view, set_length_of_typed_array};
use super::smi::from_int;
use super::tagged::{JSArrayBuffer, JSTypedArray, MaybeObject, Object, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};

/// Исход полевой части MarkDetached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkDetachedOutcome {
    /// Поля длин обнулены; миграция карты — слой Map-updater вызывающего.
    FieldsMarked,
}

/// Исход TryDetachViews примитива (bool оригинала по веткам).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TryDetachViewsOutcome {
    /// track_array_buffer_views выключен: возврат false оригинала.
    NotTracked,
    /// Views отсутствуют: возврат true оригинала.
    NoViews,
    /// Много видов или detach key: возврат false оригинала.
    ManyViews,
    /// Значение не weak heap object: возврат true оригинала.
    NotWeakView,
    /// Единственный typed view отмечен detached: возврат true.
    DetachedTypedView,
    /// Отслеживание сдано в kManyViews: возврат false.
    GaveUpTracking,
}

/// Полевая часть MarkDetached: проверка !is_on_heap и обнуление
/// raw_length typed array и raw_byte_length вида
/// (миграция map MapUpdater — слой вызывающего).
///
/// Вход: `typed`. Выход: FieldsMarked.
/// Зависимости: [`is_on_heap_of`], [`set_length_of_typed_array`], [`set_byte_length_of_view`].
/// Побочные эффекты: записывает два поля; паника у on-heap массива.
///
/// # Safety
/// Объект обязан быть валидным JSTypedArray; требование безопасности.
pub unsafe fn mark_detached_fields_of(typed: Tagged<JSTypedArray>) -> MarkDetachedOutcome {
    // SAFETY: контракт функции — валидный JSTypedArray.
    unsafe {
        assert!(!is_on_heap_of(typed), "MarkDetached: on-heap typed array");
        set_length_of_typed_array(typed, 0);
        set_byte_length_of_view(typed.unchecked_cast(), 0);
        let _ = length_of_typed_array(typed);
        let _ = byte_length_of_view(typed.unchecked_cast());
        MarkDetachedOutcome::FieldsMarked
    }
}

/// Примитив TryDetachViews без isolate: ветки оригинала по views
/// буфера с предикатами IsCell и IsJSTypedArray вызывающего map-слоя
/// (IsJSTypedArray получает нормализованный strong-указатель вида).
///
/// Вход: `buffer`; `track_views`; `is_cell`; `is_typed_array`; `barrier`.
/// Выход: исход ветки. Зависимости: [`views_of`], [`mark_detached_fields_of`], [`set_views_of`].
/// Побочные эффекты: записывает views буфера и поля typed view.
///
/// # Safety
/// Объекты обязаны быть валидными JSArrayBuffer/JSTypedArray; требование безопасности.
pub unsafe fn try_detach_views_of<B: WriteBarrierHook, C: Fn(Tagged<Object>) -> bool, T: Fn(Tagged<Object>) -> bool>(
    buffer: Tagged<JSArrayBuffer>,
    track_views: bool,
    is_cell: &C,
    is_typed_array: &T,
    barrier: &mut B,
) -> TryDetachViewsOutcome {
    // SAFETY: контракт функции — валидные буфер и вид вызывающего.
    unsafe {
        if !track_views {
            return TryDetachViewsOutcome::NotTracked;
        }
        let views = views_of(buffer, is_cell);
        if views.ptr() == from_int(0).ptr() {
            return TryDetachViewsOutcome::NoViews;
        }
        if views.ptr() == from_int(1).ptr() {
            return TryDetachViewsOutcome::ManyViews;
        }
        if views.ptr() == 0 || views.ptr() & 0b11 != 0b11 {
            return TryDetachViewsOutcome::NotWeakView;
        }
        let strong = Tagged::<Object>::from_raw((views.ptr() & !0b11usize) | 0b01usize);
        if is_typed_array(strong) {
            let typed = strong.unchecked_cast::<JSTypedArray>();
            let _ = mark_detached_fields_of(typed);
            set_views_of(
                buffer,
                Tagged::<MaybeObject>::from_raw(from_int(0).ptr()),
                WriteBarrierMode::UpdateWriteBarrier,
                barrier,
                is_cell,
            );
            return TryDetachViewsOutcome::DetachedTypedView;
        }
        set_views_of(
            buffer,
            Tagged::<MaybeObject>::from_raw(from_int(1).ptr()),
            WriteBarrierMode::UpdateWriteBarrier,
            barrier,
            is_cell,
        );
        TryDetachViewsOutcome::GaveUpTracking
    }
}

#[cfg(test)]
mod tests {
    use super::super::js_typed_array_detach::*;
    use super::super::smi::from_int;
    use super::super::tagged::{JSArrayBuffer, JSTypedArray, MaybeObject, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буферы JSArrayBuffer (72) и JSTypedArray (80).
    #[repr(align(8))]
    struct Buffer72([u8; 72]);
    #[repr(align(8))]
    struct TypedBuffer([u8; 80]);

    /// Проверяет MarkDetached поля: длины обнулены, on-heap запрещён assert-ом отдельно.
    #[test]
    fn mark_detached_zeroes_lengths() {
        let mut buf = TypedBuffer([0u8; 80]);
        let typed = Tagged::<JSTypedArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект внутри валидного выровненного буфера, base_pointer равен Smi::zero.
        unsafe {
            super::super::js_array_buffer::set_length_of_typed_array(typed, 64);
            super::super::js_array_buffer::set_byte_length_of_view(typed.unchecked_cast(), 128);
            assert_eq!(mark_detached_fields_of(typed), MarkDetachedOutcome::FieldsMarked);
            assert_eq!(super::super::js_array_buffer::length_of_typed_array(typed), 0);
            assert_eq!(super::super::js_array_buffer::byte_length_of_view(typed.unchecked_cast()), 0);
        }
    }

    /// Проверяет TryDetachViews исходды по веткам оригинала.
    #[test]
    fn try_detach_views_outcomes() {
        let mut buf = Buffer72([0u8; 72]);
        let mut typed_buf = TypedBuffer([0u8; 80]);
        let buffer = Tagged::<JSArrayBuffer>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let typed = Tagged::<JSTypedArray>::from_heap_address(std::ptr::addr_of_mut!(typed_buf.0) as usize);
        let mut barrier = RecordingBarrier::default();
        let no_cell = |_value: Tagged<Object>| false;
        let is_typed = |value: Tagged<Object>| value.ptr() == typed.ptr();
        let not_typed = |_value: Tagged<Object>| false;
        // SAFETY: объекты внутри валидных выровненных буферов.
        unsafe {
            // track_array_buffer_views выключен — false без изменений.
            assert_eq!(
                try_detach_views_of(buffer, false, &no_cell, &is_typed, &mut barrier),
                TryDetachViewsOutcome::NotTracked
            );
            // kNoView — true.
            super::super::js_array_buffer::set_views_or_detach_key(
                buffer,
                Tagged::<MaybeObject>::from_raw(from_int(0).ptr()),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            assert_eq!(
                try_detach_views_of(buffer, true, &no_cell, &is_typed, &mut barrier),
                TryDetachViewsOutcome::NoViews
            );
            // kManyViews — false.
            super::super::js_array_buffer::set_views_or_detach_key(
                buffer,
                Tagged::<MaybeObject>::from_raw(from_int(1).ptr()),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            assert_eq!(
                try_detach_views_of(buffer, true, &no_cell, &is_typed, &mut barrier),
                TryDetachViewsOutcome::ManyViews
            );
            // Единственный weak typed view — MarkDetached и сброс views в NoView.
            super::super::js_array_buffer::set_length_of_typed_array(typed, 10);
            let weak_view = Tagged::<MaybeObject>::from_raw(typed.ptr() | 0b10);
            super::super::js_array_buffer::set_views_or_detach_key(
                buffer,
                weak_view,
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            let is_typed_weak = |value: Tagged<Object>| value.ptr() == typed.ptr();
            assert_eq!(
                try_detach_views_of(buffer, true, &no_cell, &is_typed_weak, &mut barrier),
                TryDetachViewsOutcome::DetachedTypedView
            );
            assert_eq!(super::super::js_array_buffer::length_of_typed_array(typed), 0);
            assert_eq!(
                super::super::js_array_buffer::views_or_detach_key_of(buffer),
                Tagged::<MaybeObject>::from_raw(from_int(0).ptr())
            );
            // Weak не-typed view — сдача отслеживания в ManyViews.
            let weak_other = Tagged::<MaybeObject>::from_raw(0x5003);
            super::super::js_array_buffer::set_views_or_detach_key(
                buffer,
                weak_other,
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            assert_eq!(
                try_detach_views_of(buffer, true, &no_cell, &not_typed, &mut barrier),
                TryDetachViewsOutcome::GaveUpTracking
            );
            assert_eq!(
                super::super::js_array_buffer::views_or_detach_key_of(buffer),
                Tagged::<MaybeObject>::from_raw(from_int(1).ptr())
            );
        }
    }

    /// Проверяет панику MarkDetached у on-heap массива (DCHECK оригинала).
    #[test]
    #[should_panic]
    fn mark_detached_on_heap_panics() {
        let mut buf = TypedBuffer([0u8; 80]);
        let typed = Tagged::<JSTypedArray>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: объект валиден; паника ожидаема по DCHECK оригинала.
        unsafe {
            super::super::js_array_buffer::set_base_pointer(
                typed,
                Tagged::<Object>::from_raw(0x5101),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
            );
            let _ = mark_detached_fields_of(typed);
        }
    }
}
