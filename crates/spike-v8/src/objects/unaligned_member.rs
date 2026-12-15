//! Невыровненные члены и dispatch-handle член из tagged-field.h эталона
//! (вынесены из tagged_member.rs по пределу 600 строк; реэкспорт оттуда).

use super::tagged::{Address, HeapObject, Tagged};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use crate::base::strong_alias::StrongAlias;
use std::sync::atomic::{AtomicU32, Ordering};

/// Невыровненный член значения с хранилищем размера T (UnalignedValueMember).
#[repr(C, align(8))]
pub struct UnalignedValueMember<T> {
    storage: std::mem::MaybeUninit<T>,
}

impl<T> UnalignedValueMember<T> {
    /// Создаёт неинициализированный член (как default в эталоне).
    ///
    /// Вход: нет.
    /// Выход: член с неинициализированным хранилищем.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new() -> Self {
        UnalignedValueMember { storage: std::mem::MaybeUninit::uninit() }
    }

    /// Читает значение без выравнивания.
    ///
    /// Вход: нет.
    /// Выход: значение из хранилища (значение обязано было быть записано).
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хранилище обязано содержать валидное инициализированное T; требование безопасности.
    pub unsafe fn value(&self) -> T
    where
        T: Copy,
    {
        // SAFETY: контракт функции — инициализированное хранилище.
        unsafe {
            crate::base::memory::read_unaligned_value_at(self.storage.as_ptr() as *const u8)
        }
    }

    /// Записывает значение без выравнивания.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает хранилище.
    pub fn set_value(&mut self, value: T)
    where
        T: Copy,
    {
        // SAFETY: хранилище живо и валидно на size_of::<T>() байтов.
        unsafe {
            crate::base::memory::write_unaligned_value_at(self.storage.as_mut_ptr() as *mut u8, value);
        }
        // SAFETY: значение только что полностью записано.
        unsafe {
            self.storage.as_mut_ptr().write(value);
        }
    }

    /// Адрес хранилища как T* (только когда оно выровнено для T).
    ///
    /// Вход: нет.
    /// Выход: указатель на хранилище.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn address(&self) -> *const T {
        debug_assert_eq!(self.storage.as_ptr() as usize % std::mem::align_of::<T>(), 0);
        self.storage.as_ptr()
    }
}

impl<T> Default for UnalignedValueMember<T> {
    /// Неинициализированный член по умолчанию.
    fn default() -> Self {
        UnalignedValueMember::new()
    }
}

/// Невыровненный double-член (UnalignedDoubleMember в эталоне).
#[repr(C, align(8))]
pub struct UnalignedDoubleMember {
    member: UnalignedValueMember<f64>,
}

impl UnalignedDoubleMember {
    /// Создаёт неинициализированный член.
    ///
    /// Вход: нет.
    /// Выход: член.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new() -> Self {
        UnalignedDoubleMember { member: UnalignedValueMember::new() }
    }

    /// Читает double.
    ///
    /// Вход: нет.
    /// Выход: значение double (обязано быть записано ранее).
    /// Зависимости: [`UnalignedValueMember::value`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хранилище обязано содержать валидный double; требование безопасности.
    pub unsafe fn value(&self) -> f64 {
        // SAFETY: контракт функции — инициализированное хранилище.
        unsafe {
            self.member.value()
        }
    }

    /// Записывает double.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: [`UnalignedValueMember::set_value`]. Побочные эффекты: записывает хранилище.
    pub fn set_value(&mut self, value: f64) {
        self.member.set_value(value);
    }

    /// Читает биты double как u64.
    ///
    /// Вход: нет.
    /// Выход: биты значения.
    /// Зависимости: [`UnalignedValueMember::value`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хранилище обязано быть инициализировано; требование безопасности.
    pub unsafe fn value_as_bits(&self) -> u64 {
        // SAFETY: контракт функции — инициализированное хранилище u64 того же размера.
        unsafe {
            let ptr = std::ptr::addr_of!(self.member) as *const u8;
            crate::base::memory::read_unaligned_value_at::<u64>(ptr)
        }
    }

    /// Записывает биты double как u64.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: [`UnalignedValueMember::set_value`]. Побочные эффекты: записывает хранилище.
    pub fn set_value_as_bits(&mut self, value: u64) {
        // SAFETY: хранилище живо и валидно на 8 байтов.
        unsafe {
            let ptr = std::ptr::addr_of_mut!(self.member) as *mut u8;
            crate::base::memory::write_unaligned_value_at::<u64>(ptr, value);
        }
        // SAFETY: биты только что полностью записаны как u64 = f64 по размеру.
        unsafe {
            std::ptr::addr_of_mut!(self.member).cast::<f64>().write(f64::from_bits(value));
        }
    }
}

impl Default for UnalignedDoubleMember {
    /// Неинициализированный член по умолчанию.
    fn default() -> Self {
        UnalignedDoubleMember::new()
    }
}

/// Тег сильного алиаса dispatch handle (JSDispatchHandleAliasTag в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct JsDispatchHandleTag;

/// 32-битный индекс в таблице диспетчеризации (JSDispatchHandle в эталоне).
pub type JsDispatchHandle = StrongAlias<JsDispatchHandleTag, u32>;

/// Нулевой dispatch handle (kNullJSDispatchHandle в эталоне).
pub const K_NULL_JS_DISPATCH_HANDLE: JsDispatchHandle = JsDispatchHandle::new(0);

/// Член dispatch handle в объекте кучи (JSDispatchHandleMember в эталоне).
pub struct JsDispatchHandleMember {
    storage: AtomicU32,
}

impl JsDispatchHandleMember {
    /// Создаёт нулевой handle-член.
    ///
    /// Вход: нет.
    /// Выход: член с kNull значением.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new() -> Self {
        JsDispatchHandleMember { storage: AtomicU32::new(0) }
    }

    /// Расслабленная загрузка handle.
    ///
    /// Вход: нет.
    /// Выход: handle.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn relaxed_load(&self) -> JsDispatchHandle {
        JsDispatchHandle::new(self.storage.load(Ordering::Relaxed))
    }

    /// Загрузка handle с acquire.
    ///
    /// Вход: нет.
    /// Выход: handle.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn acquire_load(&self) -> JsDispatchHandle {
        JsDispatchHandle::new(self.storage.load(Ordering::Acquire))
    }

    /// Сбрасывает handle в нулевой без барьера (умирающий объект в эталоне).
    ///
    /// Вход: нет.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает ноль.
    pub fn relaxed_clear(&self) {
        self.storage.store(*K_NULL_JS_DISPATCH_HANDLE.value(), Ordering::Relaxed);
    }

    /// Расслабленная запись handle с барьером после записи.
    ///
    /// Вход: `host`; `handle`; `mode`; `barrier`.
    /// Выход: нет.
    /// Зависимости: [`WriteBarrierHook`]. Побочные эффекты: записывает handle и вызывает барьер.
    ///
    /// # Safety
    /// Хост обязан быть живым объектом кучи; требование безопасности.
    pub unsafe fn relaxed_store<B: WriteBarrierHook>(
        &self,
        host: Tagged<HeapObject>,
        handle: JsDispatchHandle,
        mode: WriteBarrierMode,
        barrier: &mut B,
    ) {
        self.storage.store(*handle.value(), Ordering::Relaxed);
        barrier.for_value(host.address(), self.slot_address(), handle.into_value() as Address, mode);
    }

    /// Адрес слота handle для барьера.
    ///
    /// Вход: нет.
    /// Выход: адрес AtomicU32 хранилища.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn slot_address(&self) -> Address {
        std::ptr::addr_of!(self.storage) as Address
    }
}

impl Default for JsDispatchHandleMember {
    /// Нулевой handle-член по умолчанию.
    fn default() -> Self {
        JsDispatchHandleMember::new()
    }
}

