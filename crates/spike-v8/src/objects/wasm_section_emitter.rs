//! `EmitSection`/`FixupSection` и вспомогательные `ZoneBuffer::reserve_u32v`/
//! `patch_u32v`/`write_string` и запись секции данных
//! (`wasm-module-builder.cc/.h`) эталона R0.
//!
//! Вход: код секции, начало зарезервированного varint и значение, буфер и
//! байты строки, сегменты данных.
//! Выход: смещение зарезервированного varint, пропатченные байты или
//! записанные секции данных/DataCount.
//! Зависимости: [`super::wasm_constants`], [`super::wasm_init_expr_opcodes`],
//! [`super::wasm_leb_helper`].
//! Побочные эффекты: дописывает и меняет байты буфера; add_data_segment и
//! add_passive_data_segment меняют список сегментов.
//! ZoneBuffer моделируется `Vec<u8>`/срезом; offset равен длине.
//! Безопасности: unsafe нет.

use super::wasm_constants::{K_DATA_COUNT_SECTION_CODE, K_DATA_SECTION_CODE, K_PASSIVE};
use super::wasm_init_expr_opcodes::{K_EXPR_END, K_EXPR_I32_CONST};
use super::wasm_leb_helper::{write_u32v, K_MAX_VAR_INT32_SIZE, K_PADDED_VAR_INT32_SIZE};

/// Сегмент данных строителя модуля (вложенный WasmDataSegment эталона).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleBuilderDataSegment {
    /// Байты сегмента.
    pub data: Vec<u8>,
    /// Адрес назначения активного сегмента.
    pub dest: u32,
    /// Копируется ли автоматически.
    pub is_active: bool,
}

/// Пишет секцию данных (часть WasmModuleBuilder::WriteTo эталона).
///
/// Вход: буфер и сегменты. Выход: нет; пустой список ничего не пишет.
/// Зависимости: [`emit_section`], [`fixup_section`], [`write_u32v`],
/// [`ModuleBuilderDataSegment`]. Побочные эффекты: дописывает секцию;
/// паникует, если число сегментов или длина данных не помещаются в u32.
pub fn write_data_section(buffer: &mut Vec<u8>, segments: &[ModuleBuilderDataSegment]) {
    if segments.is_empty() {
        return;
    }
    let start = emit_section(K_DATA_SECTION_CODE as u8, buffer);
    write_u32v(buffer, length_as_u32(segments.len()));
    for segment in segments {
        if segment.is_active {
            // Линейный сегмент памяти и константное выражение адреса.
            buffer.push(0);
            buffer.push(K_EXPR_I32_CONST as u8);
            write_u32v(buffer, segment.dest);
            buffer.push(K_EXPR_END as u8);
        } else {
            buffer.push(K_PASSIVE);
        }
        write_u32v(buffer, length_as_u32(segment.data.len()));
        buffer.extend_from_slice(&segment.data);
    }
    fixup_section(buffer, start);
}

/// Пишет секцию DataCount при наличии пассивных сегментов (часть
/// WasmModuleBuilder::WriteTo эталона).
///
/// Вход: буфер и сегменты. Выход: нет; без пассивных сегментов ничего не
/// пишет. Зависимости: [`write_u32v`]. Побочные эффекты: дописывает секцию;
/// паникует, если число сегментов не помещается в u32.
pub fn write_data_count_section(buffer: &mut Vec<u8>, segments: &[ModuleBuilderDataSegment]) {
    if segments.iter().any(|segment| !segment.is_active) {
        buffer.push(K_DATA_COUNT_SECTION_CODE as u8);
        write_u32v(buffer, 1);
        write_u32v(buffer, length_as_u32(segments.len()));
    }
}

/// Добавляет активный сегмент данных (WasmModuleBuilder::AddDataSegment
/// эталона).
///
/// Вход: список сегментов, данные и адрес. Выход: нет. Зависимости:
/// [`ModuleBuilderDataSegment`]. Побочные эффекты: добавляет сегмент.
pub fn add_data_segment(
    segments: &mut Vec<ModuleBuilderDataSegment>,
    data: &[u8],
    dest: u32,
) {
    segments.push(ModuleBuilderDataSegment {
        data: data.to_vec(),
        dest,
        is_active: true,
    });
}

/// Добавляет пассивный сегмент данных
/// (WasmModuleBuilder::AddPassiveDataSegment эталона).
///
/// Вход: список сегментов и данные. Выход: нет. Зависимости:
/// [`ModuleBuilderDataSegment`]. Побочные эффекты: добавляет сегмент с
/// dest 0 и is_active false.
pub fn add_passive_data_segment(segments: &mut Vec<ModuleBuilderDataSegment>, data: &[u8]) {
    segments.push(ModuleBuilderDataSegment {
        data: data.to_vec(),
        dest: 0,
        is_active: false,
    });
}

/// Пишет строку с LEB-длиной (ZoneBuffer::write_string эталона).
///
/// Вход: буфер и байты строки. Выход: нет. Зависимости: [`write_u32v`].
/// Побочные эффекты: дописывает длину и байты; паникует при длине больше
/// u32::MAX.
pub fn write_string(buffer: &mut Vec<u8>, name: &[u8]) {
    write_u32v(buffer, length_as_u32(name.len()));
    buffer.extend_from_slice(name);
}

/// Длина как u32: проверяемое преобразование там, где эталон делает DCHECK
/// или static_cast.
///
/// Вход: длина в байтах. Выход: та же длина u32. Зависимости: нет.
/// Побочных эффектов нет; паникует при длине больше u32::MAX.
fn length_as_u32(length: usize) -> u32 {
    u32::try_from(length).expect("длина помещается в u32")
}

/// Резервирует место под padded u32v (ZoneBuffer::reserve_u32v).
///
/// Вход: буфер. Выход: смещение резерва. Зависимости:
/// [`K_MAX_VAR_INT32_SIZE`]. Побочные эффекты: увеличивает буфер на 5
/// нулевых байт.
pub fn reserve_u32v(buffer: &mut Vec<u8>) -> usize {
    let offset = buffer.len();
    buffer.resize(offset + K_MAX_VAR_INT32_SIZE, 0);
    offset
}

/// Патчит padded u32v по смещению (ZoneBuffer::patch_u32v).
///
/// Вход: буфер, смещение и значение. Выход: нет. Зависимости:
/// [`K_PADDED_VAR_INT32_SIZE`]. Побочные эффекты: меняет 5 байт буфера;
/// паникует, если резерв выходит за границы буфера.
pub fn patch_u32v(buffer: &mut [u8], offset: usize, mut value: u32) {
    assert!(
        offset + K_PADDED_VAR_INT32_SIZE <= buffer.len(),
        "patch_u32v: резерв в пределах буфера"
    );
    for position in 0..K_PADDED_VAR_INT32_SIZE {
        let next = value >> 7;
        let out = (value & 0x7f) as u8;
        if position != K_PADDED_VAR_INT32_SIZE - 1 {
            buffer[offset + position] = 0x80 | out;
            value = next;
        } else {
            buffer[offset + position] = out;
        }
    }
}

/// Пишет код секции и placeholder длины (EmitSection эталона).
///
/// Вход: код секции и буфер. Выход: смещение placeholder для
/// [`fixup_section`]. Зависимости: [`reserve_u32v`].
/// Побочные эффекты: дописывает код и 5 байт резерва.
pub fn emit_section(code: u8, buffer: &mut Vec<u8>) -> usize {
    buffer.push(code);
    reserve_u32v(buffer)
}

/// Патчит длину секции (FixupSection эталона).
///
/// Вход: буфер и смещение из [`emit_section`]. Выход: нет.
/// Зависимости: [`patch_u32v`]. Побочные эффекты: меняет placeholder на
/// длину содержимого после него; паникует при смещении без пяти байт и если
/// длина не помещается в u32.
pub fn fixup_section(buffer: &mut [u8], start: usize) {
    let value = length_as_u32(buffer.len() - start - K_PADDED_VAR_INT32_SIZE);
    patch_u32v(buffer, start, value);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Секция с двумя байтами содержимого патчится padded-длиной.
    #[test]
    fn emits_and_fixes_section() {
        let mut buffer = Vec::new();
        let start = emit_section(0x0a, &mut buffer);
        assert_eq!(start, 1);
        assert_eq!(buffer.len(), 6);
        buffer.extend([0xAA, 0xBB]);
        fixup_section(&mut buffer, start);
        assert_eq!(
            buffer,
            vec![0x0a, 0x82, 0x80, 0x80, 0x80, 0x00, 0xAA, 0xBB]
        );
    }

    /// Строка пишется с LEB-длиной.
    #[test]
    fn writes_string() {
        let mut buffer = Vec::new();
        write_string(&mut buffer, b"name");
        assert_eq!(buffer, b"\x04name");
        let mut empty = Vec::new();
        write_string(&mut empty, b"");
        assert_eq!(empty, vec![0]);
    }

    /// Мультибайтовые dest и длина данных кодируются LEB.
    #[test]
    fn writes_multibyte_data_segment() {
        let segments = [ModuleBuilderDataSegment {
            data: vec![0; 130],
            dest: 300,
            is_active: true,
        }];
        let mut buffer = Vec::new();
        write_data_section(&mut buffer, &segments);
        // Содержимое секции: count 1, active 0, i32.const, dest LEB2, end,
        // длина данных LEB2, 130 байт = 138.
        assert_eq!(buffer[0], 11);
        assert_eq!(&buffer[1..6], &[0x8a, 0x81, 0x80, 0x80, 0x00]);
        assert_eq!(buffer[6], 1);
        assert_eq!(buffer[7], 0);
        assert_eq!(buffer[8], 0x41);
        assert_eq!(&buffer[9..11], &[0xac, 0x02]);
        assert_eq!(buffer[11], 0x0b);
        assert_eq!(&buffer[12..14], &[0x82, 0x01]);
        assert_eq!(buffer.len(), 144);
    }

    /// DataCount пишется только при пассивном сегменте.
    #[test]
    fn writes_data_count_section() {
        let active = [ModuleBuilderDataSegment {
            data: vec![],
            dest: 0,
            is_active: true,
        }];
        let mut buffer = Vec::new();
        write_data_count_section(&mut buffer, &active);
        assert!(buffer.is_empty());

        let passive = [
            ModuleBuilderDataSegment {
                data: vec![],
                dest: 0,
                is_active: true,
            },
            ModuleBuilderDataSegment {
                data: vec![],
                dest: 0,
                is_active: false,
            },
        ];
        let mut buffer = Vec::new();
        write_data_count_section(&mut buffer, &passive);
        assert_eq!(buffer, vec![12, 1, 2]);
    }

    /// Секция данных: пустой список, активный и пассивный сегменты.
    #[test]
    fn writes_data_section() {
        let mut empty = Vec::new();
        write_data_section(&mut empty, &[]);
        assert!(empty.is_empty());

        let segments = [ModuleBuilderDataSegment {
            data: vec![1, 2],
            dest: 5,
            is_active: true,
        }];
        let mut buffer = Vec::new();
        write_data_section(&mut buffer, &segments);
        assert_eq!(
            buffer,
            vec![11, 0x88, 0x80, 0x80, 0x80, 0, 1, 0, 0x41, 5, 0x0b, 2, 1, 2]
        );

        let passive = [ModuleBuilderDataSegment {
            data: vec![3, 4],
            dest: 0,
            is_active: false,
        }];
        let mut buffer = Vec::new();
        write_data_section(&mut buffer, &passive);
        assert_eq!(buffer, vec![11, 0x85, 0x80, 0x80, 0x80, 0, 1, 1, 2, 3, 4]);
    }

    /// Длина строки больше u32::MAX паникует (только 64-битные платформы,
    /// где такой usize представим).
    #[test]
    #[cfg(target_pointer_width = "64")]
    #[should_panic(expected = "длина помещается в u32")]
    fn length_overflow_panics() {
        let _ = length_as_u32(u32::MAX as usize + 1);
    }

    /// Добавление активного и пассивного сегментов.
    #[test]
    fn adds_data_segments() {
        let mut segments = Vec::new();
        add_data_segment(&mut segments, &[1, 2], 5);
        add_passive_data_segment(&mut segments, &[3]);
        assert_eq!(
            segments,
            vec![
                ModuleBuilderDataSegment {
                    data: vec![1, 2],
                    dest: 5,
                    is_active: true,
                },
                ModuleBuilderDataSegment {
                    data: vec![3],
                    dest: 0,
                    is_active: false,
                },
            ]
        );
    }

    /// Padded-кодирование крайнего значения.
    #[test]
    fn patches_max_value() {
        let mut buffer = vec![0u8; 5];
        patch_u32v(&mut buffer, 0, u32::MAX);
        assert_eq!(buffer, vec![0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
    }
}
