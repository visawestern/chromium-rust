//! Порт `ArrayBufferExtension` из `objects/js-array-buffer.h`
//! эталона R0 и extension/views-семантики `JSArrayBuffer` из
//! `js-array-buffer-inl.h` для 64-битной цели без sandbox.
//!
//! ArrayBufferExtension — нативный Malloced-объект кучи вне V8 heap:
//! backing_store shared_ptr заменён непрозрачным словом вызывающего
//! слоя (значение backing store предоставляет слой кучи/ArrayBuffer
//! tracker), accounting_state атомарно упаковывает age бит 0 и
//! accounting_length со сдвигом 1, initialized_for_gc публикуется
//! release и читается acquire барьером инициализации, marked и
//! young_gc_state — relaxed атомики GC-разметки sweeper эталона.
//! Без pointer compression extension-слот JSArrayBuffer — plain
//! адресное слово relaxed load/store/swap оригинала; extract
//! атомарно обменивает с нулём. Views-семантика: detach key
//! определяется предикатом IsCell вызывающего map-слоя (сгенерированные
//! instance type принадлежат слою генератора), views() при detach
//! key возвращает kManyViews, set_views требует weak/NoView/ManyViews.


pub use super::array_buffer_views::*;

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};

/// Сдвиг AgeField в accounting_state расширения (бит 0 в эталоне).
pub const K_ABE_AGE_SHIFT: u32 = 0;
/// Сдвиг AccountingLengthField в accounting_state (следом за Age).
pub const K_ABE_ACCOUNTING_LENGTH_SHIFT: u32 = 1;
/// Маска AgeField в accounting_state.
pub const K_ABE_AGE_MASK: u64 = 1;

/// Возраст расширения ArrayBuffer (enum Age в эталоне).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionAge {
    /// Молодое поколение.
    Young = 0,
    /// Старое поколение.
    Old = 1,
}

impl ExtensionAge {
    /// Числовое значение возраста.
    pub const fn value(self) -> u8 {
        self as u8
    }

    /// Преобразует сырое значение; недопустимые паникуют.
    ///
    /// Вход: `bits`. Выход: возраст. Зависимости: нет. Побочные эффекты: паника вне 0/1.
    pub const fn from_bits(bits: u8) -> Self {
        match bits {
            0 => ExtensionAge::Young,
            1 => ExtensionAge::Old,
            _ => panic!("недопустимый ExtensionAge из accounting_state"),
        }
    }
}

/// GC-состояние молодого расширения (enum GcState в эталоне).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum YoungGcState {
    /// Мёртвое.
    Dead = 0,
    /// Скопировано.
    Copied = 1,
    /// Продвинуто.
    Promoted = 2,
}

/// Упакованное состояние учёта расширения (AccountingState в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountingState {
    /// Сырое упакованное слово: длина учёта со сдвигом 1, возраст в бите 0.
    pub value: u64,
}

impl AccountingState {
    /// Длина учёта из упакованного состояния.
    ///
    /// Вход: нет. Выход: длина учёта. Зависимости: нет. Побочные эффекты: нет.
    pub const fn accounting_length(self) -> usize {
        (self.value >> K_ABE_ACCOUNTING_LENGTH_SHIFT) as usize
    }

    /// Возраст поколения из упакованного состояния.
    ///
    /// Вход: нет. Выход: возраст. Зависимости: нет. Побочные эффекты: паника при недопустимых битах.
    pub const fn age(self) -> ExtensionAge {
        ExtensionAge::from_bits((self.value & K_ABE_AGE_MASK) as u8)
    }
}

/// Состояние ArrayBufferExtension: backing store слово, accounting
/// атомарное слово, GC-метки и флаги trusted-копий эталона.
/// shared_ptr backing store заменён словом вызывающего слоя кучи.
pub struct ArrayBufferExtensionState {
    backing_store_word_: AtomicUsize,
    next_word_: AtomicUsize,
    accounting_state_: AtomicU64,
    initialized_for_gc_: AtomicBool,
    marked_: AtomicBool,
    young_gc_state_: AtomicU8,
    is_shared_: bool,
    is_resizable_by_js_: AtomicBool,
}

impl ArrayBufferExtensionState {
    /// Создаёт состояние расширения: accounting упаковывается из длины
    /// backing store вызывающего и возраста, initialized публикуется
    /// release как конструктор эталона.
    ///
    /// Вход: `backing_store_word`; `age`; `shared`; `resizable`;
    /// `accounting_length`. Выход: состояние.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn new(backing_store_word: usize, age: ExtensionAge, shared: bool, resizable: bool, accounting_length: usize) -> Self {
        let packed = ((accounting_length as u64) << K_ABE_ACCOUNTING_LENGTH_SHIFT) | u64::from(age.value());
        let state = ArrayBufferExtensionState {
            backing_store_word_: AtomicUsize::new(backing_store_word),
            next_word_: AtomicUsize::new(0),
            accounting_state_: AtomicU64::new(packed),
            initialized_for_gc_: AtomicBool::new(false),
            marked_: AtomicBool::new(false),
            young_gc_state_: AtomicU8::new(YoungGcState::Dead as u8),
            is_shared_: shared,
            is_resizable_by_js_: AtomicBool::new(resizable),
        };
        state.initialized_for_gc_.store(true, Ordering::Release);
        state
    }

    /// Барьер инициализации: acquire-чтение initialized_for_gc эталона.
    ///
    /// Вход: нет. Выход: нет. Зависимости: нет. Побочные эффекты: нет.
    pub fn initialization_barrier(&self) {
        let _ = self.initialized_for_gc_.load(Ordering::Acquire);
    }

    /// Инициализировано ли для GC acquire-чтением флага публикации.
    ///
    /// Вход: нет. Выход: признак инициализации.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn initialized_for_gc_acquire(&self) -> bool {
        self.initialized_for_gc_.load(Ordering::Acquire)
    }

    /// Сырое упакованное accounting_state для тестов упаковки.
    ///
    /// Вход: нет. Выход: упакованное слово.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn accounting_state_value(&self) -> u64 {
        self.accounting_state_.load(Ordering::Relaxed)
    }

    /// Длина учёта из accounting_state (accounting_length эталона).
    ///
    /// Вход: нет. Выход: длина учёта.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn accounting_length(&self) -> usize {
        (self.accounting_state_.load(Ordering::Relaxed) >> K_ABE_ACCOUNTING_LENGTH_SHIFT) as usize
    }

    /// Возраст из accounting_state (age эталона).
    ///
    /// Вход: нет. Выход: возраст поколения.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn age(&self) -> ExtensionAge {
        ExtensionAge::from_bits((self.accounting_state_.load(Ordering::Relaxed) & K_ABE_AGE_MASK) as u8)
    }

    /// Обновляет accounting_length на delta и возвращает прежнее состояние
    /// (UpdateAccountingLength эталона fetch_add/fetch_sub закодированной дельты).
    ///
    /// Вход: `delta`. Выход: прежнее упакованное слово.
    /// Зависимости: нет. Побочные эффекты: обновляет атомарное слово.
    pub fn update_accounting_length(&self, delta: i64) -> AccountingState {
        let encoded = if delta >= 0 {
            (delta as u64) << K_ABE_ACCOUNTING_LENGTH_SHIFT
        } else {
            (-delta as u64) << K_ABE_ACCOUNTING_LENGTH_SHIFT
        };
        let previous = if delta >= 0 {
            self.accounting_state_.fetch_add(encoded, Ordering::Relaxed)
        } else {
            self.accounting_state_.fetch_sub(encoded, Ordering::Relaxed)
        };
        AccountingState { value: previous }
    }

    /// Очищает accounting_length и возвращает прежнее состояние
    /// (ClearAccountingLength эталона fetch_and маской возраста).
    ///
    /// Вход: нет. Выход: прежнее упакованное слово.
    /// Зависимости: нет. Побочные эффекты: обновляет атомарное слово.
    pub fn clear_accounting_length(&self) -> AccountingState {
        AccountingState {
            value: self.accounting_state_.fetch_and(K_ABE_AGE_MASK, Ordering::Relaxed),
        }
    }

    /// Устанавливает возраст Old и возвращает прежнее состояние (SetOld эталона).
    ///
    /// Вход: нет. Выход: прежнее упакованное слово.
    /// Зависимости: нет. Побочные эффекты: обновляет атомарное слово.
    pub fn set_old(&self) -> AccountingState {
        AccountingState {
            value: self.accounting_state_.fetch_or(K_ABE_AGE_MASK, Ordering::Relaxed),
        }
    }

    /// Устанавливает возраст Young и возвращает прежнее состояние (SetYoung эталона).
    ///
    /// Вход: нет. Выход: прежнее упакованное слово.
    /// Зависимости: нет. Побочные эффекты: обновляет атомарное слово.
    pub fn set_young(&self) -> AccountingState {
        AccountingState {
            value: self
                .accounting_state_
                .fetch_and(!K_ABE_AGE_MASK, Ordering::Relaxed),
        }
    }

    /// Отмечает расширение живым relaxed-записью (Mark эталона).
    ///
    /// Вход: нет. Выход: нет. Зависимости: нет. Побочные эффекты: записывает метку.
    pub fn mark(&self) {
        self.marked_.store(true, Ordering::Relaxed);
    }

    /// Снимает метку живого relaxed-записью (Unmark эталона).
    ///
    /// Вход: нет. Выход: нет. Зависимости: нет. Побочные эффекты: записывает метку.
    pub fn unmark(&self) {
        self.marked_.store(false, Ordering::Relaxed);
    }

    /// Живо ли расширение по relaxed-метке (IsMarked эталона).
    ///
    /// Вход: нет. Выход: признак метки.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn is_marked(&self) -> bool {
        self.marked_.load(Ordering::Relaxed)
    }

    /// Текущее young GC-состояние.
    fn young_gc_state(&self) -> YoungGcState {
        match self.young_gc_state_.load(Ordering::Relaxed) {
            1 => YoungGcState::Copied,
            2 => YoungGcState::Promoted,
            _ => YoungGcState::Dead,
        }
    }

    /// Записывает young GC-состояние relaxed-записью.
    fn set_young_gc_state(&self, state: YoungGcState) {
        self.young_gc_state_.store(state as u8, Ordering::Relaxed);
    }

    /// Отмечает молодое расширение скопированным
    /// (YoungMark эталона с SBXCHECK возраста как assert).
    ///
    /// Вход: нет. Выход: нет. Зависимости: [`age`].
    /// Побочные эффекты: записывает GC-состояние; паника у старого расширения.
    pub fn young_mark(&self) {
        assert_eq!(self.age(), ExtensionAge::Young, "YoungMark только для молодого расширения");
        self.set_young_gc_state(YoungGcState::Copied);
    }

    /// Отмечает продвижение молодого расширения (YoungMarkPromoted эталона).
    ///
    /// Вход: нет. Выход: нет. Зависимости: нет. Побочные эффекты: записывает GC-состояние.
    pub fn young_mark_promoted(&self) {
        self.set_young_gc_state(YoungGcState::Promoted);
    }

    /// Снимает молодую метку в Dead (YoungUnmark эталона с проверкой возраста).
    ///
    /// Вход: нет. Выход: нет. Зависимости: [`age`].
    /// Побочные эффекты: записывает GC-состояние; паника у старого расширения.
    pub fn young_unmark(&self) {
        assert_eq!(self.age(), ExtensionAge::Young, "YoungUnmark только для молодого расширения");
        self.set_young_gc_state(YoungGcState::Dead);
    }

    /// Жива ли молодая метка: состояние не Dead (IsYoungMarked эталона).
    ///
    /// Вход: нет. Выход: признак метки.
    /// Зависимости: [`age`]. Побочные эффекты: паника у старого расширения.
    pub fn is_young_marked(&self) -> bool {
        assert_eq!(self.age(), ExtensionAge::Young, "IsYoungMarked только для молодого расширения");
        self.young_gc_state() != YoungGcState::Dead
    }

    /// Продвинуто ли молодое расширение (IsYoungPromoted эталона).
    ///
    /// Вход: нет. Выход: признак продвижения.
    /// Зависимости: [`age`]. Побочные эффекты: паника у старого расширения.
    pub fn is_young_promoted(&self) -> bool {
        assert_eq!(self.age(), ExtensionAge::Young, "IsYoungPromoted только для молодого расширения");
        self.young_gc_state() == YoungGcState::Promoted
    }

    /// Слово backing store вызывающего слоя кучи.
    ///
    /// Вход: нет. Выход: слово backing store.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn backing_store_word(&self) -> usize {
        self.backing_store_word_.load(Ordering::Relaxed)
    }

    /// Устанавливает слово backing store.
    ///
    /// Выход: нет. Зависимости: нет. Побочные эффекты: записывает слово.
    ///
    /// Вход: `word`.
    pub fn set_backing_store_word(&self, word: usize) {
        self.backing_store_word_.store(word, Ordering::Relaxed);
    }

    /// Забирает слово backing store с обнулением (RemoveBackingStore move эталона).
    ///
    /// Вход: нет. Выход: прежнее слово.
    /// Зависимости: нет. Побочные эффекты: записывает ноль.
    pub fn remove_backing_store_word(&self) -> usize {
        self.backing_store_word_.swap(0, Ordering::Relaxed)
    }

    /// Следующее расширение в списке sweeper словом вызывающего слоя.
    ///
    /// Вход: нет. Выход: слово next.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn next_word(&self) -> usize {
        self.next_word_.load(Ordering::Relaxed)
    }

    /// Устанавливает следующее расширение словом.
    ///
    /// Вход: `word`. Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает слово.
    pub fn set_next_word(&self, word: usize) {
        self.next_word_.store(word, Ordering::Relaxed);
    }

    /// Trusted-копия shared флага эталона (константное поле).
    ///
    /// Вход: нет. Выход: признак shared.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_shared(&self) -> bool {
        self.is_shared_
    }

    /// Trusted-копия resizable флага эталона.
    ///
    /// Вход: нет. Выход: признак resizable.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn is_resizable_by_js(&self) -> bool {
        self.is_resizable_by_js_.load(Ordering::Relaxed)
    }

    /// Устанавливает resizable флаг trusted-копии.
    ///
    /// Вход: `value`. Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает флаг.
    pub fn set_is_resizable_by_js(&self, value: bool) {
        self.is_resizable_by_js_.store(value, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::super::array_buffer_extension::*;
    use super::super::js_array_buffer::{set_views_or_detach_key, K_JS_ARRAY_BUFFER_HEADER_SIZE};
    use super::super::smi::from_int;
    use super::super::tagged::{JSArrayBuffer, MaybeObject, Object, Tagged, Cell};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер JSArrayBuffer (72 байта).
    #[repr(align(8))]
    struct Buffer72([u8; 72]);

    /// Проверяет состояние расширения: упаковку accounting/age и GC-метки.
    #[test]
    fn extension_state_packing_and_gc_marks() {
        assert_eq!(K_ABE_AGE_SHIFT, 0);
        assert_eq!(K_ABE_ACCOUNTING_LENGTH_SHIFT, 1);
        let state = ArrayBufferExtensionState::new(0x5000_0000, ExtensionAge::Young, false, false, 1000);
        assert_eq!(state.accounting_state_value(), 2000);
        assert_eq!(state.accounting_length(), 1000);
        assert_eq!(state.age(), ExtensionAge::Young);
        assert!(state.initialized_for_gc_acquire());
        assert!(!state.is_marked());
        state.mark();
        assert!(state.is_marked());
        state.unmark();
        assert!(!state.is_marked());
        assert!(!state.is_young_marked());
        assert!(!state.is_young_promoted());
        state.young_mark();
        assert!(state.is_young_marked());
        assert!(!state.is_young_promoted());
        state.young_mark_promoted();
        assert!(state.is_young_promoted());
        state.young_unmark();
        assert!(!state.is_young_marked());
        assert_eq!(state.backing_store_word(), 0x5000_0000);
        assert!(!state.is_shared());
        assert!(!state.is_resizable_by_js());
        state.set_is_resizable_by_js(true);
        assert!(state.is_resizable_by_js());
        state.set_backing_store_word(0x6000_0000);
        assert_eq!(state.remove_backing_store_word(), 0x6000_0000);
        assert_eq!(state.backing_store_word(), 0);
        state.set_next_word(0x7000_0000);
        assert_eq!(state.next_word(), 0x7000_0000);
    }

    /// Проверяет accounting-обновления и возраст.
    #[test]
    fn extension_accounting_updates() {
        let state = ArrayBufferExtensionState::new(0x5000_0000, ExtensionAge::Young, true, true, 1000);
        assert!(state.is_shared());
        assert!(state.is_resizable_by_js());
        let previous = state.update_accounting_length(40);
        assert_eq!(previous.accounting_length(), 1000);
        assert_eq!(previous.age(), ExtensionAge::Young);
        assert_eq!(state.accounting_length(), 1040);
        let previous = state.update_accounting_length(-40);
        assert_eq!(previous.accounting_length(), 1040);
        assert_eq!(state.accounting_length(), 1000);
        let previous = state.set_old();
        assert_eq!(previous.age(), ExtensionAge::Young);
        assert_eq!(state.age(), ExtensionAge::Old);
        let previous = state.clear_accounting_length();
        assert_eq!(previous.accounting_length(), 1000);
        assert_eq!(previous.age(), ExtensionAge::Old);
        assert_eq!(state.accounting_length(), 0);
        assert_eq!(state.age(), ExtensionAge::Old);
        let previous = state.set_young();
        assert_eq!(previous.age(), ExtensionAge::Old);
        assert_eq!(state.age(), ExtensionAge::Young);
    }

    /// Проверяет панику YoungMark у старого расширения (SBXCHECK оригинала).
    #[test]
    #[should_panic]
    fn young_mark_old_extension_panics() {
        let state = ArrayBufferExtensionState::new(0x5000_0000, ExtensionAge::Old, false, false, 10);
        state.young_mark();
    }

    /// Проверяет extension-слот JSArrayBuffer и views-семантику.
    #[test]
    fn js_array_buffer_extension_slot_and_views() {
        assert_eq!(K_JS_ARRAY_BUFFER_HEADER_SIZE, 72);
        let mut buf = Buffer72([0u8; 72]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let buffer = Tagged::<JSArrayBuffer>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        let is_cell = |value: Tagged<Object>| value.ptr() == 0x8001;
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(extension_relaxed_load(buffer), 0);
            init_extension(buffer);
            extension_relaxed_store(buffer, 0x9000_0000);
            assert_eq!(extension_relaxed_load(buffer), 0x9000_0000);
            assert_eq!(extract_extension(buffer), 0x9000_0000);
            assert_eq!(extension_relaxed_load(buffer), 0);
            assert_eq!(extract_extension(buffer), 0);
            // views: Smi 0 — NoView по умолчанию.
            std::ptr::write((base + 24) as *mut usize, from_int(0).ptr());
            assert_eq!(views_of(buffer, is_cell), Tagged::<MaybeObject>::from_raw(from_int(0).ptr()));
            assert!(!has_detach_key_of(buffer, is_cell));
            // Strong cell-слово — detach key: views дают ManyViews.
            let cell_value = Tagged::<MaybeObject>::from_raw(0x8001);
            set_views_or_detach_key(buffer, cell_value, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(has_detach_key_of(buffer, is_cell));
            assert_eq!(views_of(buffer, is_cell), Tagged::<MaybeObject>::from_raw(from_int(1).ptr()));
            assert_eq!(detach_key_of(buffer, is_cell), cell_value);
            // set_views запрещён при detach key.
            set_views_or_detach_key(buffer, Tagged::<MaybeObject>::from_raw(0x8003), WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert!(!has_detach_key_of(buffer, is_cell));
            let weak_view = Tagged::<MaybeObject>::from_raw(0x8003);
            set_views_of(buffer, weak_view, WriteBarrierMode::UpdateWriteBarrier, &mut barrier, is_cell);
            assert_eq!(views_of(buffer, is_cell), weak_view);
            let _cell_marker = Tagged::<Cell>::default();
        }
    }

    /// Проверяет панику set_views при сильном не-ManyViews значении.
    #[test]
    #[should_panic]
    fn set_views_strong_value_panics() {
        let mut buf = Buffer72([0u8; 72]);
        let buffer = Tagged::<JSArrayBuffer>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        let is_cell = |_value: Tagged<Object>| false;
        // SAFETY: объект валиден; паника ожидаема по DCHECK оригинала.
        unsafe {
            set_views_of(
                buffer,
                Tagged::<MaybeObject>::from_raw(0x9101),
                WriteBarrierMode::SkipWriteBarrier,
                &mut NoWriteBarrier,
                is_cell,
            );
        }
    }
}
