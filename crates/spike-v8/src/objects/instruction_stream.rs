//! Порт `InstructionStream` из `instruction-stream.h` и
//! `instruction-stream-inl.h` эталона R0 для 64-битной цели.
//!
//! Раскладка (база TrustedObject без полей, размер 8):
//! code (защищённый указатель) @8, relocation_info @16, затем
//! data-часть: body_size u32 @24 (constant_pool_offset на x64
//! отсутствует — embedded constant pool только PPC64; поле
//! валидации отсутствует без generated code validator),
//! unaligned size 28 с паддингом до заголовка 32 (kHeaderSize):
//! тело инструкций начинается @32 (instruction_start).
//! Выравнивание кода на x64 — 64 байта (kCodeAlignmentBits=6);
//! SizeFor округляет (header + body) вверх до кратности.
//! Слоты protected-указателей здесь — Object-слоты с барьером;
//! TrustedCast/TryCast с проверкой map по forwarding-указателям
//! относятся к GC-слою и заменены прямым приведением битов.
//! Initialize/Finalize/Relocate — фабрика/isolate-слои.


use super::tagged::{Code, HeapObject, InstructionStream, Object, Tagged, K_HEAP_OBJECT_TAG};
use super::tagged_field::{WriteBarrierHook, WriteBarrierMode};
use super::tagged_member::TaggedMember;

/// Размер базы TrustedObject (без собственных полей в эталоне).
pub const K_TRUSTED_OBJECT_SIZE: usize = 8;
/// Смещение code_ в InstructionStream.
pub const K_ISTREAM_CODE_OFFSET: usize = 8;
/// Смещение relocation_info_ в InstructionStream.
pub const K_ISTREAM_RELOCATION_INFO_OFFSET: usize = 16;
/// Начало data-части InstructionStream (kDataStart в эталоне).
pub const K_ISTREAM_DATA_START: usize = 24;
/// Смещение body_size_ в InstructionStream.
pub const K_ISTREAM_BODY_SIZE_OFFSET: usize = 24;
/// Конец untagged-полей заголовка до паддинга (kUnalignedSize в эталоне).
pub const K_ISTREAM_UNALIGNED_SIZE: usize = 28;
/// Размер заголовка InstructionStream (kHeaderSize в эталоне).
pub const K_ISTREAM_HEADER_SIZE: usize = 32;
/// Выравнивание секции метаданных (kMetadataAlignment = kIntSize).
pub const K_METADATA_ALIGNMENT: usize = 4;
/// Выравнивание кода на x64 (kCodeAlignment: 1 << 6 в globals.h).
pub const K_CODE_ALIGNMENT: usize = 64;
/// Паддинг перед объектом для выравнивания entry-адреса (alignment − header).
pub const K_CODE_ALIGNMENT_MINUS_CODE_HEADER: usize = K_CODE_ALIGNMENT - K_ISTREAM_HEADER_SIZE;

/// Адрес объекта InstructionStream без тега.
///
/// Вход: `stream`. Выход: адрес в куче. Зависимости: нет. Побочные эффекты: нет.
const fn stream_address(stream: Tagged<InstructionStream>) -> usize {
    stream.ptr().wrapping_sub(K_HEAP_OBJECT_TAG)
}

/// Ссылка на TaggedMember-слот по смещению.
///
/// Вход: `stream`; `offset`. Выход: ссылка на член поля.
/// Зависимости: [`stream_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Смещение обязано указывать на валидный слот; требование безопасности.
unsafe fn member_at<'a, T>(stream: Tagged<InstructionStream>, offset: usize) -> &'a TaggedMember<T> {
    // SAFETY: контракт помощника — валидный слот InstructionStream.
    unsafe {
        &*((stream_address(stream) + offset) as *const TaggedMember<T>)
    }
}

/// Читает code-слот с acquire (raw_code эталона; Smi-нуль при инициализации).
///
/// Вход: `stream`. Выход: сырое значение слота как Object.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn raw_code_acquire(stream: Tagged<InstructionStream>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        member_at::<Object>(stream, K_ISTREAM_CODE_OFFSET).acquire_load()
    }
}

/// Читает связанный Code с acquire прямым приведением
/// ( code эталона; TrustedCast по map — GC-слой).
///
/// Вход: `stream`. Выход: Code теми же битами слота.
/// Зависимости: [`raw_code_acquire`]. Побочные эффекты: нет.
///
/// # Safety
/// Слот обязан содержать Code; требование безопасности.
pub unsafe fn code_acquire(stream: Tagged<InstructionStream>) -> Tagged<Code> {
    // SAFETY: контракт функции — слот содержит Code.
    unsafe {
        raw_code_acquire(stream).unchecked_cast::<Code>()
    }
}

/// Пробует получить Code: None при пустом (Smi-нуль) слоте
/// (TryGetCode эталона без map-проверки TryCast — GC-слой).
///
/// Вход: `stream`. Выход: Code или None.
/// Зависимости: [`raw_code_acquire`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn try_get_code(stream: Tagged<InstructionStream>) -> Option<Tagged<Code>> {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        let raw = raw_code_acquire(stream);
        if raw.ptr() == 0 {
            None
        } else {
            Some(raw.unchecked_cast::<Code>())
        }
    }
}

/// Пробует получить Code без проверок (TryGetCodeUnchecked эталона;
/// forwarding-семантика GC здесь тождественна try_get_code).
///
/// Вход: `stream`. Выход: Code или None при пустом слоте.
/// Зависимости: [`raw_code_acquire`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn try_get_code_unchecked(stream: Tagged<InstructionStream>) -> Option<Tagged<Code>> {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        let raw = raw_code_acquire(stream);
        if raw.ptr() == 0 {
            None
        } else {
            Some(raw.unchecked_cast::<Code>())
        }
    }
}

/// Записывает code-слот с барьером (полевая запись Initialize/Finalize эталона).
///
/// Вход: `stream`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn set_code_slot<B: WriteBarrierHook>(
    stream: Tagged<InstructionStream>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        member_at::<Object>(stream, K_ISTREAM_CODE_OFFSET)
            .store_with_barrier(stream.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает relocation_info обычной загрузкой (relocation_info эталона).
///
/// Вход: `stream`. Выход: слот как Object.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn relocation_info_of(stream: Tagged<InstructionStream>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        member_at::<Object>(stream, K_ISTREAM_RELOCATION_INFO_OFFSET).load()
    }
}

/// Читает relocation_info с acquire для GC (unchecked вариант эталона).
///
/// Вход: `stream`. Выход: слот как Object.
/// Зависимости: [`member_at`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn unchecked_relocation_info(stream: Tagged<InstructionStream>) -> Tagged<Object> {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        member_at::<Object>(stream, K_ISTREAM_RELOCATION_INFO_OFFSET).acquire_load()
    }
}

/// Записывает relocation_info с барьером.
///
/// Вход: `stream`; `value`; `mode`; `barrier`. Выход: нет.
/// Зависимости: [`member_at`]. Побочные эффекты: записывает слот и вызывает барьер.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn set_relocation_info_slot<B: WriteBarrierHook>(
    stream: Tagged<InstructionStream>,
    value: Tagged<Object>,
    mode: WriteBarrierMode,
    barrier: &mut B,
) {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        member_at::<Object>(stream, K_ISTREAM_RELOCATION_INFO_OFFSET)
            .store_with_barrier(stream.unchecked_cast::<HeapObject>(), value, mode, barrier);
    }
}

/// Читает body_size_ обычной загрузкой u32 (DECL_PRIMITIVE_GETTER эталона).
///
/// Вход: `stream`. Выход: размер тела в байтах.
/// Зависимости: [`stream_address`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn body_size_of(stream: Tagged<InstructionStream>) -> u32 {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        std::ptr::read((stream_address(stream) + K_ISTREAM_BODY_SIZE_OFFSET) as *const u32)
    }
}

/// Адрес начала инструкций: адрес объекта плюс заголовок.
///
/// Вход: `stream`. Выход: instruction_start эталона.
/// Зависимости: [`stream_address`]. Побочные эффекты: нет.
pub const fn instruction_start_address(stream: Tagged<InstructionStream>) -> usize {
    stream_address(stream) + K_ISTREAM_HEADER_SIZE
}

/// Адрес конца тела: instruction_start плюс body_size.
///
/// Вход: `stream`. Выход: body_end эталона.
/// Зависимости: [`instruction_start_address`], [`body_size_of`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn body_end_address(stream: Tagged<InstructionStream>) -> usize {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        instruction_start_address(stream) + body_size_of(stream) as usize
    }
}

/// Округляет значение вверх до кратности степени двойки.
///
/// Вход: `value`; `alignment` — степень двойки. Выход: округлённое значение.
/// Зависимости: нет. Побочные эффекты: нет.
const fn round_up(value: usize, alignment: usize) -> usize {
    (value + alignment - 1) & !(alignment - 1)
}

/// Хвостовой паддинг тела до кратности выравнивания кода
/// (TrailingPaddingSizeFor эталона).
///
/// Вход: `body_size`. Выход: размер паддинга.
/// Зависимости: [`round_up`]. Побочные эффекты: нет.
pub const fn trailing_padding_for(body_size: u32) -> u32 {
    let total = round_up(K_ISTREAM_HEADER_SIZE + body_size as usize, K_CODE_ALIGNMENT);
    (total - K_ISTREAM_HEADER_SIZE - body_size as usize) as u32
}

/// Полный размер объекта для заданного размера тела (SizeFor эталона).
///
/// Вход: `body_size`. Выход: размер с паддингом.
/// Зависимости: [`trailing_padding_for`]. Побочные эффекты: нет.
pub const fn size_for(body_size: u32) -> u32 {
    K_ISTREAM_HEADER_SIZE as u32 + body_size + trailing_padding_for(body_size)
}

/// Размер объекта по хранимому body_size (Size эталона).
///
/// Вход: `stream`. Выход: полный размер.
/// Зависимости: [`body_size_of`], [`size_for`]. Побочные эффекты: нет.
///
/// # Safety
/// Объект обязан быть валидным InstructionStream; требование безопасности.
pub unsafe fn stream_size(stream: Tagged<InstructionStream>) -> u32 {
    // SAFETY: контракт функции — валидный InstructionStream.
    unsafe {
        size_for(body_size_of(stream))
    }
}

/// Объект по адресу внутри тела (FromTargetAddress эталона без
/// embedded-blob проверки isolate-слоя).
///
/// Вход: `address` — адрес в теле инструкций. Выход: объект потока.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn from_target_address(address: usize) -> Tagged<InstructionStream> {
    Tagged::from_heap_address(address - K_ISTREAM_HEADER_SIZE)
}

/// Объект по адресу entry-указателя (FromEntryAddress эталона:
/// читает адресное слово по локации и вычитает заголовок).
///
/// Вход: `location` — адрес ячейки entry-указателя. Выход: объект потока.
/// Зависимости: нет. Побочные эффекты: нет.
///
/// # Safety
/// Локация обязана содержать валидный entry-адрес; требование безопасности.
pub unsafe fn from_entry_address(location: usize) -> Tagged<InstructionStream> {
    // SAFETY: контракт функции — валидный entry-адрес по локации.
    unsafe {
        let entry = std::ptr::read(location as *const usize);
        Tagged::from_heap_address(entry - K_ISTREAM_HEADER_SIZE)
    }
}

#[cfg(test)]
mod tests {
    use super::super::instruction_stream::*;
    use super::super::tagged::{Code, InstructionStream, Object, Tagged};
    use super::super::tagged_field::{NoWriteBarrier, RecordingBarrier, WriteBarrierMode};

    /// Буфер объекта и ячейка entry-адреса.
    #[repr(align(64))]
    struct Buffer([u8; 256]);
    #[repr(align(8))]
    struct WordBuffer([u8; 16]);

    /// Проверяет раскладку заголовка, слоты и математику размеров.
    #[test]
    fn instruction_stream_layout_and_slots() {
        assert_eq!(K_TRUSTED_OBJECT_SIZE, 8);
        assert_eq!(K_ISTREAM_CODE_OFFSET, 8);
        assert_eq!(K_ISTREAM_RELOCATION_INFO_OFFSET, 16);
        assert_eq!(K_ISTREAM_DATA_START, 24);
        assert_eq!(K_ISTREAM_BODY_SIZE_OFFSET, 24);
        assert_eq!(K_ISTREAM_UNALIGNED_SIZE, 28);
        assert_eq!(K_ISTREAM_HEADER_SIZE, 32);
        assert_eq!(K_METADATA_ALIGNMENT, 4);
        assert_eq!(K_CODE_ALIGNMENT, 64);
        assert_eq!(K_CODE_ALIGNMENT_MINUS_CODE_HEADER, 32);
        let mut buf = Buffer([0u8; 256]);
        let base = std::ptr::addr_of_mut!(buf.0) as usize;
        let stream = Tagged::<InstructionStream>::from_heap_address(base);
        let mut barrier = RecordingBarrier::default();
        // SAFETY: объект внутри валидного выровненного буфера.
        unsafe {
            assert_eq!(try_get_code(stream), None);
            assert_eq!(try_get_code_unchecked(stream), None);
            let code = Tagged::<Code>::from_raw(0xd101);
            set_code_slot(stream, code.unchecked_cast::<Object>(), WriteBarrierMode::UpdateWriteBarrier, &mut barrier);
            assert_eq!(barrier.calls, 1);
            assert_eq!(raw_code_acquire(stream).ptr(), code.ptr());
            assert_eq!(code_acquire(stream), code);
            assert_eq!(try_get_code(stream), Some(code));
            assert_eq!(try_get_code_unchecked(stream), Some(code));
            let reloc = Tagged::<Object>::from_raw(0xd102);
            set_relocation_info_slot(stream, reloc, WriteBarrierMode::SkipWriteBarrier, &mut NoWriteBarrier);
            assert_eq!(relocation_info_of(stream), reloc);
            assert_eq!(unchecked_relocation_info(stream), reloc);
            std::ptr::write((base + K_ISTREAM_BODY_SIZE_OFFSET) as *mut u32, 100);
            assert_eq!(body_size_of(stream), 100);
            assert_eq!(instruction_start_address(stream), base + 32);
            assert_eq!(body_end_address(stream), base + 132);
            assert_eq!(stream_size(stream), 192);
            assert_eq!(trailing_padding_for(100), 60);
            assert_eq!(size_for(32), 64);
            assert_eq!(size_for(0), 64);
            assert_eq!(trailing_padding_for(0), 32);
            assert_eq!(from_target_address(base + 32), stream);
            let mut word_buf = WordBuffer([0u8; 16]);
            let location = std::ptr::addr_of_mut!(word_buf.0) as usize;
            std::ptr::write(location as *mut usize, base + 32);
            assert_eq!(from_entry_address(location), stream);
        }
    }
}
