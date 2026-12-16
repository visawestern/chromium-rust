//! Порт базы `String` из `v8/src/objects/string.h` и `string-inl.h`
//! эталона R0: длина строк и размеры данных с padding последовательных
//! строк.
//!
//! Соответствие имён: `String::length()` → [`length`],
//! `length(AcquireLoadTag)` → [`length_acquire`], прямая запись
//! публичного поля length_ → [`set_length`], `Encoding` → [`Encoding`],
//! `SeqString::DataAndPaddingSizes` → [`DataAndPaddingSizes`],
//! `GetDataAndPaddingSizes()` формулы → [`data_and_padding_sizes_for`],
//! `ClearPadding()` → [`clear_padding_at`]. Раскладка (наследуется от
//! Name): map @0, raw_hash_field @8, length_ u32 @12, данные с @16 —
//! смещения сверены структурной репликой классов на том же clang
//! (sizeof(String)=16, offsetof length_=12), поскольку сгенерированный
//! Torque/metagen заголовок в дереве эталона отсутствует. Чтение/запись
//! плоского содержимого не-последовательных строк (Cons/Sliced/Thin) —
//! отдельные слои поверх этого ядра.

use super::primitive_array_base::object_pointer_align;
use super::tagged::{String, Tagged, K_HEAP_OBJECT_TAG};
use std::sync::atomic::{AtomicU32, Ordering};

/// Смещение length_ в объекте String.
pub const K_STRING_LENGTH_OFFSET: usize = 12;
/// Размер заголовка String (sizeof(String) на целевой схеме).
pub const K_STRING_HEADER_SIZE: usize = 16;
/// Максимальная длина строки API (64-бит: (1<<29)-24, v8-primitive.h).
pub const K_STRING_MAX_LENGTH: u32 = (1 << 29) - 24;

/// Кодировка внутренней строки (String::Encoding в эталоне).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Encoding {
    /// Однобайтовая кодировка.
    OneByte = 0,
    /// Двухбайтовая кодировка.
    TwoByte = 1,
}

impl Encoding {
    /// Числовое значение кодировки.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

/// Размеры данных и хвостового padding последовательной строки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataAndPaddingSizes {
    /// Размер данных с заголовком (DataSizeFor).
    pub data_size: i32,
    /// Размер хвостового выравнивания до SizeFor.
    pub padding_size: i32,
}

/// Адрес объекта строки без тега.
///
/// Вход: `string`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn string_address(string: Tagged<String>) -> usize {
    string.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Сырой указатель на поле length_.
///
/// Вход: `string`. Выход: указатель на u32 длины.
/// Зависимости: [`string_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
unsafe fn length_ptr(string: Tagged<String>) -> *mut u32 {
    (string_address(string) + K_STRING_LENGTH_OFFSET) as *mut u32
}

/// Атомарное представление поля length_.
///
/// Вход: `string`. Выход: ссылка на AtomicU32 длины.
/// Зависимости: [`length_ptr`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
unsafe fn length_atomic<'a>(string: Tagged<String>) -> &'a AtomicU32 {
    // SAFETY: контракт помощника — валидное поле длины строки.
    unsafe {
        &*(length_ptr(string) as *const AtomicU32)
    }
}

/// Обычная загрузка длины строки.
///
/// Вход: `string`. Выход: длина в единицах кода.
/// Зависимости: [`length_ptr`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn length(string: Tagged<String>) -> u32 {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        std::ptr::read(length_ptr(string))
    }
}

/// Загрузка длины с acquire (вариант с AcquireLoadTag в эталоне).
///
/// Вход: `string`. Выход: длина в единицах кода.
/// Зависимости: [`length_atomic`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn length_acquire(string: Tagged<String>) -> u32 {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        length_atomic(string).load(Ordering::Acquire)
    }
}

/// Обычная запись поля длины (публичное поле length_ в эталоне).
///
/// Вход: `string`; `value`. Выход: нет.
/// Зависимости: [`length_ptr`]. Побочные эффекты: записывает поле длины.
///
/// # Safety
/// Строка обязана быть валидным изменяемым объектом String; требование безопасности.
pub unsafe fn set_length(string: Tagged<String>, value: u32) {
    // SAFETY: контракт функции — валидная изменяемая строка.
    unsafe {
        std::ptr::write(length_ptr(string), value);
    }
}

/// Размеры данных и padding для длины и размера элемента (формулы эталона).
///
/// Вход: `len`; `element_size`. Выход: data_size = header + len*size (wrap),
/// padding_size = align8(data_size) - data_size.
/// Зависимости: [`object_pointer_align`]. Побочные эффекты: нет.
pub const fn data_and_padding_sizes_for(len: i32, element_size: i32) -> DataAndPaddingSizes {
    let data_size = (K_STRING_HEADER_SIZE as i32).wrapping_add(len.wrapping_mul(element_size));
    DataAndPaddingSizes { data_size, padding_size: object_pointer_align(data_size) - data_size }
}

/// Обнуляет только padding-байты по размерам (ClearPadding в эталоне).
///
/// Вход: `address` объекта; `sizes`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: записывает нули в padding.
///
/// # Safety
/// Область от address валидна на data_size + padding_size байтов; требование безопасности.
pub unsafe fn clear_padding_at(address: usize, sizes: DataAndPaddingSizes) {
    if sizes.padding_size == 0 {
        return;
    }
    // SAFETY: контракт функции — валидная область строки.
    unsafe {
        std::ptr::write_bytes(
            (address + sizes.data_size as usize) as *mut u8,
            0,
            sizes.padding_size as usize,
        );
    }
}

/// Диспетчер чтения символа по представлению строки (Get-подобная
/// диспетчеризация оригинала по instance_type карты): плоские строки
/// читаются напрямую, Cons идёт в левую/правую часть по длине левой,
/// Sliced прибавляет offset родителя, Thin следует через actual.
/// External-представления пока не поддерживаются и паникуют.
///
/// Вход: `string`; `index` в пределах длины (проверка всегда активна).
/// Выход: код символа uc16.
/// Зависимости: [`super::map::instance_type`], предикаты instance_type,
/// аксессоры cons/thin/sliced и get плоских строк. Побочные эффекты: нет.
///
/// # Safety
/// Строка и все достижимые части обязаны быть валидными объектами String
/// с корректными картами; требование безопасности.
pub unsafe fn get_char_at(mut string: Tagged<String>, mut index: u32) -> u16 {
    // SAFETY: контракт функции — валидная строка и достижимые части.
    unsafe {
        loop {
            assert!(index < length(string), "get_char_at: индекс за пределами строки");
            let map = super::heap_object::map_word_relaxed(string.unchecked_cast()).to_map();
            let instance_type = super::map::instance_type(map);
            if super::instance_type::is_seq_one_byte_string(instance_type) {
                return u16::from(super::seq_one_byte_string::get(string.unchecked_cast(), index));
            }
            if super::instance_type::is_seq_two_byte_string(instance_type) {
                return super::seq_two_byte_string::get(string.unchecked_cast(), index);
            }
            if super::instance_type::is_thin_string(instance_type) {
                string = super::thin_string::actual(string.unchecked_cast()).unchecked_cast();
            } else if super::instance_type::is_sliced_string(instance_type) {
                let sliced = string.unchecked_cast();
                index += super::sliced_string::offset(sliced) as u32;
                string = super::sliced_string::parent(sliced);
            } else if super::instance_type::is_cons_string(instance_type) {
                let cons = string.unchecked_cast();
                let left = super::cons_string::first(cons);
                let left_length = length(left);
                if index < left_length {
                    string = left;
                } else {
                    index -= left_length;
                    string = super::cons_string::second(cons);
                }
            } else {
                panic!("get_char_at: неподдерживаемое представление строки (instance_type {instance_type:#x})");
            }
        }
    }
}

/// Строка под обёрткой (String::GetUnderlying эталона): требует плоскую
/// косвенную строку; поле parent_/first_/actual_ лежит на общем смещении,
/// поэтому читается доступом SlicedString.
///
/// Вход: `string`. Выход: родительская (подлежащая) строка.
/// Зависимости: [`is_flat`], [`super::string_shape::StringShape`],
/// [`super::sliced_string::parent`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидной плоской косвенной String; требование
/// безопасности.
pub unsafe fn get_underlying(string: Tagged<String>) -> Tagged<String> {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        assert!(is_flat(string), "GetUnderlying: строка обязана быть плоской");
        let shape = super::string_shape::StringShape::new_from_string(string);
        assert!(shape.is_indirect(), "GetUnderlying: строка обязана быть косвенной");
        super::sliced_string::parent(string.unchecked_cast())
    }
}

/// Чтение символа без guard (String::Get(uint32_t) эталона): DCHECK,
/// что guard не нужен, затем GetImpl.
///
/// Вход: `string`; `index`; `guard` (план доступа раунда 274).
/// Выход: код символа. Зависимости: [`get_char_at`],
/// [`super::shared_string_access::AccessGuardPlan`].
/// Побочные эффекты: паника при нужном guard или индексе за границей.
///
/// # Safety
/// Строка и достижимые части обязаны быть валидными String; требование
/// безопасности.
pub unsafe fn get_of(
    string: Tagged<String>,
    index: u32,
    guard: super::shared_string_access::AccessGuardPlan,
) -> u16 {
    assert_eq!(
        guard,
        super::shared_string_access::AccessGuardPlan::NotNeeded,
        "String::Get: guard не нужен"
    );
    // SAFETY: контракт функции.
    unsafe { get_char_at(string, index) }
}

/// Запись символа (String::Set эталона): DCHECK индекса и последовательности
/// как assert, затем запись в подтип по кодировке.
///
/// Вход: `string`; `index`; `value`.
/// Выход: нет. Зависимости: [`length`], [`super::string_shape::StringShape`],
/// [`is_one_byte_representation`], seq_set обоих подтипов.
/// Побочные эффекты: записывает символ; паника при нарушении DCHECK.
///
/// # Safety
/// Строка обязана быть валидной изменяемой последовательной String;
/// требование безопасности.
pub unsafe fn set_char_at(string: Tagged<String>, index: u32, value: u16) {
    // SAFETY: контракт функции — валидная изменяемая последовательная строка.
    unsafe {
        assert!(index < length(string), "String::Set: индекс в пределах длины");
        let shape = super::string_shape::StringShape::new_from_string(string);
        assert!(shape.is_sequential(), "String::Set: последовательная строка");
        if super::string_representation::is_one_byte_representation(string) {
            super::seq_one_byte_string::seq_set(string.unchecked_cast(), index, value);
        } else {
            super::seq_two_byte_string::seq_set(string.unchecked_cast(), index, value);
        }
    }
}

/// Плоская ли строка (String::IsFlat эталона): не-cons всегда плоская,
/// иначе ConsString::IsFlat (пустая вторая часть).
///
/// Вход: `string`. Выход: плоская ли строка.
/// Зависимости: [`super::map::instance_type`], предикат cons,
/// [`super::cons_string::is_flat`]. Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn is_flat(string: Tagged<String>) -> bool {
    // SAFETY: контракт функции — валидная строка.
    unsafe {
        let map = super::heap_object::map_word_relaxed(string.unchecked_cast()).to_map();
        let instance_type = super::map::instance_type(map);
        if !super::instance_type::is_cons_string(instance_type) {
            return true;
        }
        super::cons_string::is_flat(string.unchecked_cast())
    }
}

/// Разделяемая ли строка (String::IsShared эталона): форма shared.
/// DCHECK_IMPLIES с HeapLayout::InAnySharedSpace требует раскладки кучи
/// и остаётся вызывающему слою.
///
/// Вход: `string`. Выход: разделяемая ли строка.
/// Зависимости: [`super::string_shape::StringShape`].
/// Побочные эффекты: нет.
///
/// # Safety
/// Строка обязана быть валидным объектом String; требование безопасности.
pub unsafe fn is_shared(string: Tagged<String>) -> bool {
    // SAFETY: контракт функции — валидная строка.
    unsafe { super::string_shape::StringShape::new_from_string(string).is_shared() }
}

#[cfg(test)]
mod tests {
    use super::super::cons_string::{K_CONS_STRING_FIRST_OFFSET, K_CONS_STRING_SECOND_OFFSET};
    use super::super::instance_type::{CONS_TWO_BYTE_STRING_TYPE, SEQ_ONE_BYTE_STRING_TYPE, SEQ_TWO_BYTE_STRING_TYPE, SHARED_SEQ_ONE_BYTE_STRING_TYPE, SLICED_ONE_BYTE_STRING_TYPE};
    use super::super::map::set_instance_type;
    use super::super::map_word::MapWord;
    use super::super::seq_one_byte_string::seq_set_chars;
    use super::super::shared_string_access::AccessGuardPlan;
    use super::super::sliced_string::K_SLICED_STRING_PARENT_OFFSET;
    use super::super::string::*;
    use super::super::tagged::{Map, String, Tagged};
    use super::super::thin_string::K_THIN_STRING_ACTUAL_OFFSET;

    /// Выровненный буфер строки на 32 байта.
    #[repr(align(8))]
    struct StringBuffer([u8; 48]);

    /// Выровненный буфер карты на 72 байта.
    #[repr(align(8))]
    struct MapBytes([u8; 72]);

    /// Создаёт карту заданного типа и отдаёт замыканию.
    fn with_map<R>(instance_type: u16, f: impl FnOnce(Tagged<Map>) -> R) -> R {
        let mut buf = MapBytes([0u8; 72]);
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта внутри валидного выровненного буфера.
        unsafe { set_instance_type(map, instance_type) };
        f(map)
    }

    /// Создаёт строку в буфере и отдаёт замыканию её и адрес буфера.
    fn with_string<R>(f: impl FnOnce(Tagged<String>, usize) -> R) -> R {
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        f(string, base)
    }

    /// Проверяет Get без guard: чтение символа при NotNeeded.
    #[test]
    fn string_get() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    seq_set_chars(string.unchecked_cast(), 0, b"abc");
                    assert_eq!(get_of(string, 1, AccessGuardPlan::NotNeeded), u16::from(b'b'));
                }
            })
        });
    }

    /// Проверяет DCHECK ненужности guard в Get.
    #[test]
    #[should_panic]
    fn string_get_with_guard_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    let _ = get_of(string, 0, AccessGuardPlan::Needed);
                }
            })
        });
    }

    /// Проверяет Set: запись символа в последовательные строки обеих
    /// кодировок.
    #[test]
    fn string_set() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    set_char_at(string, 1, 0x42);
                    assert_eq!(get_char_at(string, 1), 0x42);
                    assert_eq!(*((base + super::super::seq_one_byte_string::K_SEQ_ONE_BYTE_HEADER_SIZE) as *const u8).add(1), 0x42);
                }
            })
        });
        with_map(SEQ_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    set_char_at(string, 0, 0x4f60);
                    assert_eq!(get_char_at(string, 0), 0x4f60);
                }
            })
        });
    }

    /// Проверяет DCHECK индекса в Set.
    #[test]
    #[should_panic]
    fn string_set_out_of_bounds_panics() {
        with_map(SEQ_ONE_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 3);
                    set_char_at(string, 3, 0x41);
                }
            })
        });
    }

    /// Проверяет DCHECK последовательности в Set.
    #[test]
    #[should_panic]
    fn string_set_non_sequential_panics() {
        with_map(CONS_TWO_BYTE_STRING_TYPE, |map| {
            with_string(|string, base| {
                // SAFETY: карта и строка внутри валидных буферов.
                unsafe {
                    std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
                    set_length(string, 2);
                    set_char_at(string, 0, 0x41);
                }
            })
        });
    }

    /// Проверяет GetUnderlying: общее смещение first/parent/actual и
    /// возврат родителя нарезанной строки.
    #[test]
    fn string_get_underlying() {
        assert_eq!(K_CONS_STRING_FIRST_OFFSET, K_SLICED_STRING_PARENT_OFFSET);
        assert_eq!(K_CONS_STRING_FIRST_OFFSET, K_THIN_STRING_ACTUAL_OFFSET);
        let mut map_buf = [0u8; 72];
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf) as usize);
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        let mut parent_buf = StringBuffer([0u8; 48]);
        let parent = Tagged::<String>::from_heap_address(std::ptr::addr_of_mut!(parent_buf.0) as usize);
        // SAFETY: карта и строки внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, SLICED_ONE_BYTE_STRING_TYPE);
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            std::ptr::write((base + K_SLICED_STRING_PARENT_OFFSET) as *mut usize, parent.ptr());
            set_length(parent, 2);
            assert_eq!(get_underlying(string).ptr(), parent.ptr());
        }
    }

    /// Проверяет DCHECK косвенности GetUnderlying: прямая строка паникует.
    #[test]
    #[should_panic]
    fn get_underlying_direct_panics() {
        let mut map_buf = [0u8; 72];
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf) as usize);
        let mut buf = StringBuffer([0u8; 48]);
        let string = Tagged::<String>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта и строка внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            std::ptr::write(std::ptr::addr_of_mut!(buf.0) as *mut usize, MapWord::from_map(map).ptr());
            let _ = get_underlying(string);
        }
    }

    /// Проверяет DCHECK плоской строки GetUnderlying: cons с непустой
    /// второй частью паникует.
    #[test]
    #[should_panic]
    fn get_underlying_non_flat_panics() {
        let mut map_buf = [0u8; 72];
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf) as usize);
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        let mut right_buf = StringBuffer([0u8; 48]);
        let right = Tagged::<String>::from_heap_address(std::ptr::addr_of_mut!(right_buf.0) as usize);
        // SAFETY: карта и строки внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, CONS_TWO_BYTE_STRING_TYPE);
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            std::ptr::write((base + K_CONS_STRING_SECOND_OFFSET) as *mut usize, right.ptr());
            set_length(right, 2);
            let _ = get_underlying(string);
        }
    }

    /// Проверяет IsFlat: не-cons всегда плоская, cons зависит от длины
    /// второй части.
    #[test]
    fn string_is_flat() {
        let mut map_buf = [0u8; 72];
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf) as usize);
        let mut buf = StringBuffer([0u8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        let mut right_buf = StringBuffer([0u8; 48]);
        let right = Tagged::<String>::from_heap_address(std::ptr::addr_of_mut!(right_buf.0) as usize);
        // SAFETY: карта и строки внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, CONS_TWO_BYTE_STRING_TYPE);
            std::ptr::write(base as *mut usize, MapWord::from_map(map).ptr());
            std::ptr::write((base + K_CONS_STRING_SECOND_OFFSET) as *mut usize, right.ptr());
            set_length(right, 0);
            assert!(is_flat(string));
            set_length(right, 2);
            assert!(!is_flat(string));
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            assert!(is_flat(string));
        }
    }

    /// Проверяет IsShared по форме строки.
    #[test]
    fn string_is_shared() {
        let mut map_buf = [0u8; 72];
        let map = Tagged::<Map>::from_heap_address(std::ptr::addr_of_mut!(map_buf) as usize);
        let mut buf = StringBuffer([0u8; 48]);
        let string = Tagged::<String>::from_heap_address(std::ptr::addr_of_mut!(buf.0) as usize);
        // SAFETY: карта и строка внутри валидных выровненных буферов.
        unsafe {
            set_instance_type(map, SHARED_SEQ_ONE_BYTE_STRING_TYPE);
            std::ptr::write(std::ptr::addr_of_mut!(buf.0) as *mut usize, MapWord::from_map(map).ptr());
            assert!(is_shared(string));
            set_instance_type(map, SEQ_ONE_BYTE_STRING_TYPE);
            assert!(!is_shared(string));
        }
    }

    /// Проверяет раскладку String, длину и размеры данных с padding.
    #[test]
    fn string_layout_and_padding() {
        assert_eq!(K_STRING_LENGTH_OFFSET, 12);
        assert_eq!(K_STRING_HEADER_SIZE, 16);
        assert_eq!(K_STRING_MAX_LENGTH, (1u32 << 29) - 24);
        assert_eq!(Encoding::OneByte.value(), 0);
        assert_eq!(Encoding::TwoByte.value(), 1);
        let mut buf = StringBuffer([0xffu8; 48]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let string = Tagged::<String>::from_heap_address(base);
        // SAFETY: строка внутри валидного выровненного буфера.
        unsafe {
            set_length(string, 5);
            assert_eq!(length(string), 5);
            assert_eq!(length_acquire(string), 5);
            assert_eq!(buf.0[12], 5);
            let sizes = data_and_padding_sizes_for(5, 1);
            assert_eq!(sizes, DataAndPaddingSizes { data_size: 21, padding_size: 3 });
            let sizes2 = data_and_padding_sizes_for(3, 2);
            assert_eq!(sizes2, DataAndPaddingSizes { data_size: 22, padding_size: 2 });
            clear_padding_at(base, sizes);
            assert_eq!(buf.0[21], 0);
            assert_eq!(buf.0[23], 0);
            assert_eq!(buf.0[20], 0xff);
        }
    }
}
