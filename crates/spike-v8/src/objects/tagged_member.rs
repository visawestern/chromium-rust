//! Порт TaggedMember, UnalignedValueMember, UnalignedDoubleMember и
//! JSDispatchHandleMember из `v8/src/objects/tagged-field.h` и их тел из
//! `tagged-field-inl.h` эталона R0 для конфигурации без сжатия указателей.
//!
//! Соответствие имён: `TaggedMember<T>` → [`TaggedMember`],
//! `load/store/Relaxed_/Acquire_/SeqCst_` варианты → методы с теми же
//! порядками, `*_no_write_barrier` — без хука барьера,
//! `UnalignedValueMember<T>` → [`UnalignedValueMember`],
//! `UnalignedDoubleMember` → [`UnalignedDoubleMember`],
//! `JSDispatchHandleMember` → [`JsDispatchHandleMember`].
//! Барьерная ветка вызывается после записи, кроме Smi-типа, где эталон
//! гарантированно пропускает барьер (if constexpr !Smi).

use super::tagged::{Address, HeapObject, Tagged};
use super::tagged_field::{FieldTypeKind, WriteBarrierHook, WriteBarrierMode, TaggedT};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Член-указатель внутри объекта кучи (TaggedMember<T> в эталоне).
pub struct TaggedMember<T> {
    storage: AtomicUsize,
    _marker: PhantomData<T>,
}

impl<T> TaggedMember<T> {
    /// Создаёт нулевой член.
    ///
    /// Вход: нет.
    /// Выход: член с нулевым словом.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new() -> Self {
        TaggedMember { storage: AtomicUsize::new(0), _marker: PhantomData }
    }

    /// Сырое указатель на слот члена.
    ///
    /// Вход: нет.
    /// Выход: указатель на AtomicUsize хранилища.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn slot_ptr(&self) -> *mut TaggedT {
        std::ptr::addr_of!(self.storage) as *mut TaggedT
    }

    /// Вызывает барьер для не-Smi типа после записи (WriteBarrier в эталоне).
    ///
    /// Вход: `host`; `value`; `mode`; `barrier`.
    /// Выход: нет.
    /// Зависимости: [`WriteBarrierHook`]. Побочные эффекты: вызов хука барьера.
    fn barrier_after<B: WriteBarrierHook>(
        &self,
        host: Tagged<HeapObject>,
        value: Tagged<T>,
        mode: WriteBarrierMode,
        barrier: &mut B,
    ) where
        T: FieldTypeKind,
    {
        if !T::IS_SMI {
            barrier.for_value(host.address(), self.slot_ptr() as Address, value.ptr(), mode);
        }
    }

    /// Обычная загрузка члена.
    ///
    /// Вход: нет.
    /// Выход: значение члена.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Член обязан быть живым полем корректно размещённого объекта; требование безопасности.
    pub unsafe fn load(&self) -> Tagged<T> {
        // SAFETY: контракт функции — живой валидный член.
        unsafe {
            Tagged::from_raw(std::ptr::read(self.slot_ptr()))
        }
    }

    /// Расслабленная загрузка члена.
    ///
    /// Вход: нет.
    /// Выход: значение члена.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Член обязан быть живым полем корректно размещённого объекта; требование безопасности.
    pub unsafe fn relaxed_load(&self) -> Tagged<T> {
        Tagged::from_raw(self.storage.load(Ordering::Relaxed))
    }

    /// Загрузка acquire.
    ///
    /// Вход: нет.
    /// Выход: значение члена.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Член обязан быть живым полем корректно размещённого объекта; требование безопасности.
    pub unsafe fn acquire_load(&self) -> Tagged<T> {
        Tagged::from_raw(self.storage.load(Ordering::Acquire))
    }

    /// Загрузка seq_cst.
    ///
    /// Вход: нет.
    /// Выход: значение члена.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Член обязан быть живым полем корректно размещённого объекта; требование безопасности.
    pub unsafe fn seq_cst_load(&self) -> Tagged<T> {
        Tagged::from_raw(self.storage.load(Ordering::SeqCst))
    }

    /// Обычная запись без барьера.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Член обязан быть живым полем корректно размещённого объекта; требование безопасности.
    pub unsafe fn store_no_write_barrier(&self, value: Tagged<T>) {
        // SAFETY: контракт функции — живой валидный член.
        unsafe {
            std::ptr::write(self.slot_ptr(), value.ptr());
        }
    }

    /// Расслабленная запись без барьера.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Член обязан быть живым полем корректно размещённого объекта; требование безопасности.
    pub unsafe fn relaxed_store_no_write_barrier(&self, value: Tagged<T>) {
        self.storage.store(value.ptr(), Ordering::Relaxed);
    }

    /// Запись release без барьера.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Член обязан быть живым полем корректно размещённого объекта; требование безопасности.
    pub unsafe fn release_store_no_write_barrier(&self, value: Tagged<T>) {
        self.storage.store(value.ptr(), Ordering::Release);
    }

    /// Запись seq_cst без барьера.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Член обязан быть живым полем корректно размещённого объекта; требование безопасности.
    pub unsafe fn seq_cst_store_no_write_barrier(&self, value: Tagged<T>) {
        self.storage.store(value.ptr(), Ordering::SeqCst);
    }

    /// Обычная запись с барьером после записи (пропуск для Smi как в эталоне).
    ///
    /// Вход: `host`; `value`; `mode`; `barrier`.
    /// Выход: нет.
    /// Зависимости: [`WriteBarrierHook`]. Побочные эффекты: записывает слот и вызывает барьер.
    ///
    /// # Safety
    /// Член и хост обязаны быть живыми полями объектов кучи; требование безопасности.
    pub unsafe fn store_with_barrier<B: WriteBarrierHook>(
        &self,
        host: Tagged<HeapObject>,
        value: Tagged<T>,
        mode: WriteBarrierMode,
        barrier: &mut B,
    ) where
        T: FieldTypeKind,
    {
        // SAFETY: контракт функции — живой валидный член.
        unsafe {
            self.store_no_write_barrier(value);
        }
        self.barrier_after(host, value, mode, barrier);
    }

    /// Расслабленная запись с барьером.
    ///
    /// Вход: `host`; `value`; `mode`; `barrier`.
    /// Выход: нет.
    /// Зависимости: [`WriteBarrierHook`]. Побочные эффекты: записывает слот и вызывает барьер.
    ///
    /// # Safety
    /// Член и хост обязаны быть живыми; требование безопасности.
    pub unsafe fn relaxed_store_with_barrier<B: WriteBarrierHook>(
        &self,
        host: Tagged<HeapObject>,
        value: Tagged<T>,
        mode: WriteBarrierMode,
        barrier: &mut B,
    ) where
        T: FieldTypeKind,
    {
        self.relaxed_store_no_write_barrier(value);
        self.barrier_after(host, value, mode, barrier);
    }

    /// Запись release с барьером.
    ///
    /// Вход: `host`; `value`; `mode`; `barrier`.
    /// Выход: нет.
    /// Зависимости: [`WriteBarrierHook`]. Побочные эффекты: записывает слот и вызывает барьер.
    ///
    /// # Safety
    /// Член и хост обязаны быть живыми; требование безопасности.
    pub unsafe fn release_store_with_barrier<B: WriteBarrierHook>(
        &self,
        host: Tagged<HeapObject>,
        value: Tagged<T>,
        mode: WriteBarrierMode,
        barrier: &mut B,
    ) where
        T: FieldTypeKind,
    {
        self.release_store_no_write_barrier(value);
        self.barrier_after(host, value, mode, barrier);
    }

    /// Запись seq_cst с барьером.
    ///
    /// Вход: `host`; `value`; `mode`; `barrier`.
    /// Выход: нет.
    /// Зависимости: [`WriteBarrierHook`]. Побочные эффекты: записывает слот и вызывает барьер.
    ///
    /// # Safety
    /// Член и хост обязаны быть живыми; требование безопасности.
    pub unsafe fn seq_cst_store_with_barrier<B: WriteBarrierHook>(
        &self,
        host: Tagged<HeapObject>,
        value: Tagged<T>,
        mode: WriteBarrierMode,
        barrier: &mut B,
    ) where
        T: FieldTypeKind,
    {
        self.seq_cst_store_no_write_barrier(value);
        self.barrier_after(host, value, mode, barrier);
    }

    /// Обмен seq_cst с барьером; возвращает прежнее значение.
    ///
    /// Вход: `host`; `value`; `mode`; `barrier`.
    /// Выход: прежнее значение члена.
    /// Зависимости: [`WriteBarrierHook`]. Побочные эффекты: записывает слот и вызывает барьер.
    ///
    /// # Safety
    /// Член и хост обязаны быть живыми; требование безопасности.
    pub unsafe fn seq_cst_swap<B: WriteBarrierHook>(
        &self,
        host: Tagged<HeapObject>,
        value: Tagged<T>,
        mode: WriteBarrierMode,
        barrier: &mut B,
    ) -> Tagged<T>
    where
        T: FieldTypeKind,
    {
        let old = Tagged::from_raw(self.storage.swap(value.ptr(), Ordering::SeqCst));
        self.barrier_after(host, value, mode, barrier);
        old
    }

    /// SeqCst-сравнение с обменом с барьером; возвращает прежнее значение.
    ///
    /// Вход: `host`; `expected`; `value`; `mode`; `barrier`.
    /// Выход: прежнее значение члена.
    /// Зависимости: [`WriteBarrierHook`]. Побочные эффекты: возможная запись и вызов барьера.
    ///
    /// # Safety
    /// Член и хост обязаны быть живыми; требование безопасности.
    pub unsafe fn seq_cst_compare_and_swap<B: WriteBarrierHook>(
        &self,
        host: Tagged<HeapObject>,
        expected: Tagged<T>,
        value: Tagged<T>,
        mode: WriteBarrierMode,
        barrier: &mut B,
    ) -> Tagged<T>
    where
        T: FieldTypeKind,
    {
        let old = Tagged::from_raw(
            self.storage
                .compare_exchange(expected.ptr(), value.ptr(), Ordering::SeqCst, Ordering::SeqCst)
                .unwrap_or_else(|actual| actual),
        );
        self.barrier_after(host, value, mode, barrier);
        old
    }
}

impl<T> Default for TaggedMember<T> {
    /// Нулевой член по умолчанию.
    fn default() -> Self {
        TaggedMember::new()
    }
}

/// Реэкспорт невыровненных членов и dispatch-handle (предел строк файла).
pub use super::unaligned_member::{
    JsDispatchHandleMember, JsDispatchHandleTag, UnalignedDoubleMember, UnalignedValueMember,
    K_NULL_JS_DISPATCH_HANDLE, JsDispatchHandle,
};

#[cfg(test)]
mod tests {
    use super::super::smi::from_int;
    use super::super::tagged::{HeapObject, Object, Smi, Tagged};
    use super::super::tagged_member::{
        JsDispatchHandleMember, TaggedMember, UnalignedDoubleMember, UnalignedValueMember, WriteBarrierMode,
    };
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier};

    /// Объект с членом-указателем как в классах V8.
    #[repr(C)]
    struct Holder {
        /// Tagged-член.
        member: TaggedMember<Object>,
    }

    /// Проверяет load/store члена всеми порядками и барьер ровно один раз.
    #[test]
    fn member_orders_and_barrier() {
        let mut holder = Holder { member: TaggedMember::new() };
        let host = Tagged::<HeapObject>::from_heap_address(std::ptr::addr_of_mut!(holder) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: член внутри валидного объекта holder.
        unsafe {
            holder.member.store_with_barrier(
                host,
                Tagged::<Object>::from_raw(from_int(3).ptr()),
                WriteBarrierMode::UpdateWriteBarrier,
                &mut barrier,
            );
            assert_eq!(barrier.calls, 1);
            assert_eq!(barrier.last_mode, Some(WriteBarrierMode::UpdateWriteBarrier));
            assert_eq!(holder.member.load().ptr(), from_int(3).ptr());
            holder.member.relaxed_store_no_write_barrier(Tagged::<Object>::from_raw(from_int(4).ptr()));
            assert_eq!(holder.member.relaxed_load().ptr(), from_int(4).ptr());
            assert_eq!(holder.member.acquire_load().ptr(), from_int(4).ptr());
            holder.member.release_store_no_write_barrier(Tagged::<Object>::from_raw(from_int(5).ptr()));
            assert_eq!(holder.member.seq_cst_load().ptr(), from_int(5).ptr());
            holder.member.seq_cst_store_no_write_barrier(Tagged::<Object>::from_raw(from_int(6).ptr()));
            assert_eq!(barrier.calls, 1);
            let old = holder.member.seq_cst_swap(host, Tagged::<Object>::from_raw(from_int(7).ptr()), WriteBarrierMode::UpdateWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(old.ptr(), from_int(6).ptr());
            let mut noop = NoWriteBarrier;
            let prev = holder.member.seq_cst_compare_and_swap(
                host,
                Tagged::<Object>::from_raw(from_int(7).ptr()),
                Tagged::<Object>::from_raw(from_int(8).ptr()),
                WriteBarrierMode::SkipWriteBarrier,
                &mut noop,
            );
            assert_eq!(prev.ptr(), from_int(7).ptr());
            assert_eq!(holder.member.load().ptr(), from_int(8).ptr());
        }
    }

    /// Проверяет, что Smi-член никогда не вызывает барьер (if constexpr в эталоне).
    #[test]
    fn smi_member_skips_barrier() {
        let mut member = TaggedMember::<Smi>::new();
        let host = Tagged::<HeapObject>::from_heap_address(std::ptr::addr_of_mut!(member) as usize);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: член — валидная локальная переменная.
        unsafe {
            member.store_with_barrier(host, from_int(9), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
        }
        assert_eq!(barrier.calls, 0);
        // SAFETY: член — валидная локальная переменная.
        unsafe {
            assert_eq!(member.load().value(), 9);
        }
    }

    /// Проверяет невыровненные члены и dispatch-handle член.
    #[test]
    fn unaligned_and_dispatch_members() {
        let mut member = UnalignedValueMember::<u32>::new();
        member.set_value(0xdead_beef);
        // SAFETY: значение записано перед чтением.
        unsafe {
            assert_eq!(member.value(), 0xdead_beef);
        }
        assert!(!member.address().is_null());
        let mut dbl = UnalignedDoubleMember::new();
        dbl.set_value_as_bits(0x3ff0_0000_0000_0000);
        // SAFETY: значение записано перед чтением.
        unsafe {
            assert_eq!(dbl.value(), 1.0);
            assert_eq!(dbl.value_as_bits(), 0x3ff0_0000_0000_0000);
        }
        let handle_member = JsDispatchHandleMember::new();
        assert_eq!(handle_member.relaxed_load().into_value(), 0);
        // SAFETY: член — валидная локальная переменная; хост используется
        // только адресом для барьера no-op режима.
        unsafe {
            let host = Tagged::<HeapObject>::from_raw(0x1001);
            handle_member.relaxed_store(host, super::super::tagged_member::JsDispatchHandle::new(5), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
        }
        assert_eq!(handle_member.acquire_load().into_value(), 5);
        handle_member.relaxed_clear();
        assert_eq!(handle_member.relaxed_load().into_value(), 0);
        let _ = WriteBarrierMode::SkipWriteBarrierScope;
    }
}
