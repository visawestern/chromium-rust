//! Порт `AccessorPair` из `v8/src/objects/struct.h` и `struct-inl.h`
//! эталона R0 для 64-битной цели.
//!
//! Соответствие имён: `getter()`/`set_getter` → [`getter`]/[`set_getter`]
//! (плюс acquire/release варианты), `setter()`/`set_setter` → аналогично,
//! `get`/`set` с AccessorComponent → [`get_component`]/[`set_component`]/
//! [`set_component_release`], `SetComponents` → [`set_components`]
//! (пропуск null-значений по корням вызывающего), `Equals` → [`equals`],
//! `AccessorComponent` → [`AccessorComponent`]. Раскладка: getter_ @8,
//! setter_ @16, размер 24 (база Struct — одно map-слово).

use super::roots::ReadOnlyRoots;
use super::tagged::{AccessorPair, HeapObject, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Смещение getter_ в AccessorPair.
pub const K_ACCESSOR_PAIR_GETTER_OFFSET: usize = 8;
/// Смещение setter_ в AccessorPair.
pub const K_ACCESSOR_PAIR_SETTER_OFFSET: usize = 16;
/// Размер объекта AccessorPair в байтах.
pub const K_ACCESSOR_PAIR_SIZE: usize = 24;

/// Компонент пары аксессора (AccessorComponent в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccessorComponent {
    /// Геттер.
    Getter = 0,
    /// Сеттер.
    Setter = 1,
}

impl AccessorComponent {
    /// Числовое значение компонента.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

/// Адрес объекта без тега.
///
/// Вход: `pair`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn pair_address(pair: Tagged<AccessorPair>) -> usize {
    pair.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-поле пары по смещению.
///
/// Вход: `pair`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`pair_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидное поле AccessorPair; требование безопасности.
unsafe fn member_at<'a>(pair: Tagged<AccessorPair>, offset: usize) -> &'a TaggedMember<Object> {
    // SAFETY: контракт помощника — валидное поле AccessorPair по смещению.
    unsafe {
        &*((pair_address(pair) + offset) as *const TaggedMember<Object>)
    }
}

/// Читает геттер обычной загрузкой (getter() в эталоне).
///
/// Вход: `pair`. Выход: значение геттера.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn getter(pair: Tagged<AccessorPair>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        member_at(pair, K_ACCESSOR_PAIR_GETTER_OFFSET).load()
    }
}

/// Читает геттер с acquire.
///
/// Вход: `pair`. Выход: значение геттера.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn getter_acquire(pair: Tagged<AccessorPair>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        member_at(pair, K_ACCESSOR_PAIR_GETTER_OFFSET).acquire_load()
    }
}

/// Записывает геттер с барьером.
///
/// Вход: `pair`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn set_getter<B: WriteBarrierHook>(
    pair: Tagged<AccessorPair>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        member_at(pair, K_ACCESSOR_PAIR_GETTER_OFFSET)
            .store_with_barrier(pair.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает геттер с release и барьером.
///
/// Вход: `pair`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn set_getter_release<B: WriteBarrierHook>(
    pair: Tagged<AccessorPair>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        member_at(pair, K_ACCESSOR_PAIR_GETTER_OFFSET)
            .release_store_with_barrier(pair.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает сеттер обычной загрузкой (setter() в эталоне).
///
/// Вход: `pair`. Выход: значение сеттера.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn setter(pair: Tagged<AccessorPair>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        member_at(pair, K_ACCESSOR_PAIR_SETTER_OFFSET).load()
    }
}

/// Читает сеттер с acquire.
///
/// Вход: `pair`. Выход: значение сеттера.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn setter_acquire(pair: Tagged<AccessorPair>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        member_at(pair, K_ACCESSOR_PAIR_SETTER_OFFSET).acquire_load()
    }
}

/// Записывает сеттер с барьером.
///
/// Вход: `pair`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn set_setter<B: WriteBarrierHook>(
    pair: Tagged<AccessorPair>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        member_at(pair, K_ACCESSOR_PAIR_SETTER_OFFSET)
            .store_with_barrier(pair.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Записывает сеттер с release и барьером.
///
/// Вход: `pair`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает поле и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn set_setter_release<B: WriteBarrierHook>(
    pair: Tagged<AccessorPair>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        member_at(pair, K_ACCESSOR_PAIR_SETTER_OFFSET)
            .release_store_with_barrier(pair.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Диспетчер чтения компонента (get в эталоне).
///
/// Вход: `pair`; `component`. Выход: значение компонента.
/// Зависимости: [`getter`], [`setter`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn get_component(pair: Tagged<AccessorPair>, component: AccessorComponent) -> Tagged<Object> {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        match component {
            AccessorComponent::Getter => getter(pair),
            AccessorComponent::Setter => setter(pair),
        }
    }
}

/// Диспетчер записи компонента (set в эталоне).
///
/// Вход: `pair`; `component`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`set_getter`], [`set_setter`]. Побочные эффекты: записывает компонент.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn set_component<B: WriteBarrierHook>(
    pair: Tagged<AccessorPair>,
    component: AccessorComponent,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        match component {
            AccessorComponent::Getter => set_getter(pair, value, mode, barrier),
            AccessorComponent::Setter => set_setter(pair, value, mode, barrier),
        }
    }
}

/// Устанавливает оба компонента, пропуская null-значения по корням
/// (SetComponents эталона: IsNull против корней isolate).
///
/// Вход: `pair`; `getter_value`; `setter_value`; `mode`; `barrier`; `roots`.
/// Выход: нет. Зависимости: [`set_getter`], [`set_setter`], [`ReadOnlyRoots::is_null`].
/// Побочные эффекты: записывает ненулевые компоненты.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn set_components<B: WriteBarrierHook>(
    pair: Tagged<AccessorPair>,
    getter_value: Tagged<Object>,
    setter_value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
    roots: &ReadOnlyRoots,
) {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        if !roots.is_null(getter_value) {
            set_getter(pair, getter_value, mode, barrier);
        }
        if !roots.is_null(setter_value) {
            set_setter(pair, setter_value, mode, barrier);
        }
    }
}

/// Равны ли оба компонента ожидаемым значениям (Equals эталона).
///
/// Вход: `pair`; `getter_value`; `setter_value`. Выход: сравнение обоих полей.
/// Зависимости: [`getter`], [`setter`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным AccessorPair; требование безопасности.
pub unsafe fn equals(
    pair: Tagged<AccessorPair>,
    getter_value: Tagged<Object>,
    setter_value: Tagged<Object>,
) -> bool {
    // SAFETY: контракт функции — валидная пара.
    unsafe {
        getter(pair) == getter_value && setter(pair) == setter_value
    }
}

#[cfg(test)]
mod tests {
    use super::super::accessor_pair::*;
    use super::super::roots::ReadOnlyRoots;
    use super::super::tagged::{AccessorPair, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Выровненный буфер пары на 24 байта.
    #[repr(align(8))]
    struct PairBuffer([u8; 24]);

    /// Значение корня фикстуры по индексу.
    fn root_value(index: usize) -> Tagged<Object> {
        Tagged::<Object>::from_heap_address(0x1000 + index * 0x100)
    }

    /// Проверяет getter/setter компоненты пары и SetComponents с корнями.
    #[test]
    fn accessor_pair_components() {
        assert_eq!(K_ACCESSOR_PAIR_GETTER_OFFSET, 8);
        assert_eq!(K_ACCESSOR_PAIR_SETTER_OFFSET, 16);
        assert_eq!(K_ACCESSOR_PAIR_SIZE, 24);
        assert_eq!(AccessorComponent::Getter.value(), 0);
        assert_eq!(AccessorComponent::Setter.value(), 1);
        let roots = ReadOnlyRoots::new([
            root_value(0),
            root_value(1),
            root_value(2),
            root_value(3),
            root_value(4),
            root_value(5),
            root_value(6),
            root_value(7),
            root_value(8),
            root_value(9),
            root_value(10),
            root_value(11),
            root_value(12),
            root_value(13),
            root_value(14),
            root_value(15),
            root_value(16),
        ]);
        let mut buf = PairBuffer([0u8; 24]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let pair = Tagged::<AccessorPair>::from_heap_address(base);
        let getter_value = Tagged::<Object>::from_raw(0x3001);
        let setter_value = Tagged::<Object>::from_raw(0x3009);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: пара внутри валидного выровненного буфера.
        unsafe {
            set_getter(pair, getter_value, WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            set_setter(pair, setter_value, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(getter(pair), getter_value);
            assert_eq!(getter_acquire(pair), getter_value);
            assert_eq!(setter(pair), setter_value);
            assert_eq!(get_component(pair, AccessorComponent::Getter), getter_value);
            assert_eq!(get_component(pair, AccessorComponent::Setter), setter_value);
            assert!(equals(pair, getter_value, setter_value));
            assert!(!equals(pair, setter_value, getter_value));
            set_component(pair, AccessorComponent::Getter, Tagged::<Object>::from_raw(0x4001), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(getter(pair).ptr(), 0x4001);
            set_getter_release(pair, getter_value, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(getter(pair), getter_value);
            set_components(pair, roots.null_value(), Tagged::<Object>::from_raw(0x5001), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier, &roots);
            assert_eq!(getter(pair), getter_value);
            assert_eq!(setter(pair).ptr(), 0x5001);
            assert_eq!(std::ptr::read((base + 8) as *const usize), getter_value.ptr());
            assert_eq!(std::ptr::read((base + 16) as *const usize), 0x5001);
        }
    }
}
