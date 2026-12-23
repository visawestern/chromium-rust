//! Порт `SourcePositionTableBuilder` и `SourcePositionTableIterator`
//! из `codegen/source-position-table.h` и `.cc` эталона R0.
//!
//! Кодирование (source-position-table.cc): записи — дельты от
//! предыдущей (code_offset и source_position), varint по 7 бит
//! данных и старшему more-биту на байт, least-significant byte
//! первым; source delta — zig-zag. В закодированном code_offset
//! младшие биты: is_statement @0, is_breakable @1,
//! is_absolute_source @2 (внешние SourcePosition с младшим битом
//! сырого значения 1 пишутся абсолютом). Итератор применяет фильтр
//! JavaScriptOnly/ExternalOnly/All по биту external и опционально
//! пропускает первую FunctionEntry-запись (code_offset −1).
//! Builder пишущий таблицу в TrustedByteArray (фабрика) и handles
//! здесь не нужны: чистые байтовые функции и итератор по срезу.


/// Bytecode offset записи входа функции (`kFunctionEntryBytecodeOffset` в globals.h).
pub const K_FUNCTION_ENTRY_BYTECODE_OFFSET: i32 = -1;
/// Сентинел завершения итератора (`kDone` в эталоне).
pub const K_DONE: i32 = -1;

/// Одна запись таблицы позиций (PositionTableEntry в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionTableEntry {
    /// Сырая позиция в исходнике (SourcePosition::raw).
    pub source_position: i64,
    /// Смещение кода (code_offset).
    pub code_offset: i32,
    /// Позиция оператора (statement) или выражения.
    pub is_statement: bool,
    /// Разрешена ли breakpoint-остановка на позиции.
    pub is_breakable: bool,
}

impl Default for PositionTableEntry {
    /// Запись по умолчанию эталона: source 0, FunctionEntry offset,
    /// не statement, breakable.
    fn default() -> Self {
        PositionTableEntry {
            source_position: 0,
            code_offset: K_FUNCTION_ENTRY_BYTECODE_OFFSET,
            is_statement: false,
            is_breakable: true,
        }
    }
}

/// Фильтр итерации по типу позиций (IterationFilter в эталоне).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IterationFilter {
    /// Только JavaScript-позиции.
    JavaScriptOnly = 0,
    /// Только внешние позиции.
    ExternalOnly = 1,
    /// Все позиции.
    All = 2,
}

impl IterationFilter {
    /// Числовое значение фильтра эталона.
    pub const fn value(self) -> u32 {
        self as u32
    }
}

/// Фильтр пропуска FunctionEntry-записи (FunctionEntryFilter в эталоне).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionEntryFilter {
    /// Пропускать первую FunctionEntry-запись, если она есть.
    SkipFunctionEntry = 0,
    /// Не пропускать FunctionEntry-запись.
    DontSkipFunctionEntry = 1,
}

/// Кодирует беззнаковый varint (7 бит данных на байт, старший more-бит).
///
/// Вход: `bytes`; `value`. Выход: нет.
/// Зависимости: нет. Побочные эффекты: дописывает байты в вектор.
pub fn encode_uint(bytes: &mut Vec<u8>, value: u32) {
    encode_u64(bytes, u64::from(value));
}

/// Кодирует u64 varint внутренним циклом эталона.
fn encode_u64(bytes: &mut Vec<u8>, mut value: u64) {
    loop {
        let more = value > 0x7f;
        let current = u8::from(more) << 7 | (value as u8 & 0x7f);
        bytes.push(current);
        value >>= 7;
        if !more {
            break;
        }
    }
}

/// Кодирует знаковое i64 zig-zag varint-ом (EncodeInt эталона).
///
/// Вход: `bytes`; `value`. Выход: нет.
/// Зависимости: [`encode_uint`]. Побочные эффекты: дописывает байты в вектор.
pub fn encode_int_i64(bytes: &mut Vec<u8>, value: i64) {
    let zigzag = (value.wrapping_shl(1) ^ (value >> 63)) as u64;
    encode_u64(bytes, zigzag);
}

/// Декодирует беззнаковый varint; обрезанные и сверхдлинные данные
/// вызывают панику (в C++ это UB/DCHECK, в порте — проверяемый отказ).
///
/// Вход: `bytes`; `index` продвигается по таблице. Выход: значение.
/// Зависимости: нет. Побочные эффекты: паника на конце буфера и переполнении.
pub fn decode_uint(bytes: &[u8], index: &mut usize) -> u32 {
    u32::try_from(decode_u64(bytes, index)).expect("varint таблицы позиций вне u32")
}

/// Декодирует u64 varint внутренним циклом эталона (DecodeUInt<T> по ширине T).
///
/// Вход: `bytes`; `index` продвигается по таблице. Выход: значение.
/// Зависимости: нет. Побочные эффекты: паника на конце буфера и продолжении сверх 64 бит.
pub fn decode_u64(bytes: &[u8], index: &mut usize) -> u64 {
    let mut decoded: u64 = 0;
    let mut shift: u32 = 0;
    loop {
        let current = *bytes.get(*index).expect("varint выходит за таблицу позиций");
        *index += 1;
        if shift >= 64 {
            panic!("varint таблицы позиций длиннее 64 бит");
        }
        decoded |= u64::from(current & 0x7f) << shift;
        shift += 7;
        if current & 0x80 == 0 {
            break;
        }
    }
    decoded
}

/// Декодирует знаковое i64 из zig-zag varint (DecodeInt эталона).
///
/// Вход: `bytes`; `index` продвигается по таблице. Выход: значение.
/// Зависимости: [`decode_uint`]. Побочные эффекты: паника на обрезанной таблице.
pub fn decode_int_i64(bytes: &[u8], index: &mut usize) -> i64 {
    let zigzag = decode_u64(bytes, index);
    ((zigzag >> 1) as i64) ^ (-((zigzag & 1) as i64))
}

/// Пишет одну запись кодированием эталона: упакованный code_offset
/// с тремя младшими битами флагов, затем zig-zag source delta.
///
/// Вход: `bytes`; `delta` — запись-дельта; `absolute` — абсолютна ли source-позиция.
/// Выход: нет. Зависимости: [`encode_uint`], [`encode_int_i64`].
/// Побочные эффекты: дописывает байты; паника при отрицательной дельте кода.
///
/// # Panics
/// Дельта code_offset отрицательна.
pub fn encode_entry(bytes: &mut Vec<u8>, delta: &PositionTableEntry, absolute: bool) {
    assert!(delta.code_offset >= 0, "дельта code_offset отрицательна");
    let encoded_entry = ((delta.code_offset as u32) << 3)
        | (u32::from(absolute) << 2)
        | (u32::from(delta.is_breakable) << 1)
        | u32::from(delta.is_statement);
    encode_uint(bytes, encoded_entry);
    encode_int_i64(bytes, delta.source_position);
}

/// Читает одну запись: возвращает дельту записи и флаг абсолютной source-позиции.
///
/// Вход: `bytes`; `index` продвигается по таблице. Выход: (дельта, absolute).
/// Зависимости: [`decode_uint`], [`decode_int_i64`]. Побочные эффекты: паника на обрезанной таблице.
pub fn decode_entry(bytes: &[u8], index: &mut usize) -> (PositionTableEntry, bool) {
    let tmp = decode_uint(bytes, index);
    let entry = PositionTableEntry {
        code_offset: i32::try_from(tmp >> 3).expect("code_offset записи вне i32"),
        source_position: decode_int_i64(bytes, index),
        is_statement: tmp & 1 != 0,
        is_breakable: tmp & 0b010 != 0,
    };
    let absolute = tmp & 0b100 != 0;
    (entry, absolute)
}

/// Строитель таблицы позиций (SourcePositionTableBuilder эталона):
/// держит уже записанную предыдущую запись для дельт и буфер байтов.
#[derive(Debug, Clone, Default)]
pub struct SourcePositionTableBuilder {
    bytes_: Vec<u8>,
    previous_: PositionTableEntry,
}

impl SourcePositionTableBuilder {
    /// Новый строитель с предыдущей записью по умолчанию эталона.
    pub fn new() -> Self {
        SourcePositionTableBuilder {
            bytes_: Vec::new(),
            previous_: PositionTableEntry::default(),
        }
    }

    /// Добавляет абсолютную запись с вычислением дельты
    /// (AddEntry эталона; внешние позиции пишутся абсолютом).
    ///
    /// Вход: `entry` — абсолютная запись. Выход: нет.
    /// Зависимости: [`encode_entry`]. Побочные эффекты: дописывает таблицу.
    pub fn add_entry(&mut self, entry: PositionTableEntry) {
        let mut delta = PositionTableEntry {
            source_position: entry.source_position - self.previous_.source_position,
            code_offset: entry.code_offset - self.previous_.code_offset,
            is_statement: entry.is_statement,
            is_breakable: entry.is_breakable,
        };
        let absolute = entry.source_position & 1 != 0;
        if absolute {
            delta.source_position = entry.source_position;
        }
        encode_entry(&mut self.bytes_, &delta, absolute);
        self.previous_ = entry;
    }

    /// Добавляет позицию по сырому значению (AddPosition эталона;
    /// известная позиция обязана иметь ненулевой raw — DCHECK оригинала).
    ///
    /// Вход: `code_offset`; `source_raw` ненулевой; `statement`; `breakable`. Выход: нет.
    /// Зависимости: [`add_entry`]. Побочные эффекты: дописывает таблицу; паника при Unknown.
    pub fn add_position(&mut self, code_offset: usize, source_raw: i64, statement: bool, breakable: bool) {
        assert!(source_raw != 0, "SourcePosition обязана быть известной");
        self.add_entry(PositionTableEntry {
            source_position: source_raw,
            code_offset: code_offset as i32,
            is_statement: statement,
            is_breakable: breakable,
        });
    }

    /// Возвращает закодированные байты таблицы (ToSourcePositionTableVector эталона).
    ///
    /// Вход: нет. Выход: копия таблицы. Зависимости: нет. Побочные эффекты: нет.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.bytes_.clone()
    }
}

/// Сохраняемое состояние итератора (IndexAndPositionState эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexAndPositionState {
    index_: i32,
    position_: PositionTableEntry,
    iteration_filter_: IterationFilter,
    function_entry_filter_: FunctionEntryFilter,
}

/// Итератор по таблице позиций (SourcePositionTableIterator эталона)
/// поверх среза байтов (Vector-вариант конструктора оригинала).
#[derive(Debug, Clone)]
pub struct SourcePositionTableIterator<'a> {
    bytes_: &'a [u8],
    index_: i32,
    current_: PositionTableEntry,
    iteration_filter_: IterationFilter,
    function_entry_filter_: FunctionEntryFilter,
}

impl<'a> SourcePositionTableIterator<'a> {
    /// Создаёт итератор и выполняет Initialize эталона (первый Advance
    /// и опциональный пропуск FunctionEntry).
    ///
    /// Вход: `bytes`; фильтры. Выход: итератор на первой подходящей записи.
    /// Зависимости: [`advance`]. Побочные эффекты: паника на обрезанной таблице.
    pub fn new(
        bytes: &'a [u8],
        iteration_filter: IterationFilter,
        function_entry_filter: FunctionEntryFilter,
    ) -> Self {
        let mut iterator = SourcePositionTableIterator {
            bytes_: bytes,
            index_: 0,
            current_: PositionTableEntry::default(),
            iteration_filter_: iteration_filter,
            function_entry_filter_: function_entry_filter,
        };
        iterator.initialize();
        iterator
    }

    /// Инициализирует итератор первой подходящей записью и при
    /// необходимости пропускает FunctionEntry (Initialize эталона).
    ///
    /// Вход: нет. Выход: нет.
    /// Зависимости: [`advance`]. Побочные эффекты: продвигает индекс и текущую запись.
    fn initialize(&mut self) {
        self.advance();
        if self.function_entry_filter_ == FunctionEntryFilter::SkipFunctionEntry
            && self.current_.code_offset == K_FUNCTION_ENTRY_BYTECODE_OFFSET
            && !self.done()
        {
            self.advance();
        }
    }

    /// Переходит к следующей подходящей по фильтру записи (Advance эталона);
    /// абсолютные source-позиции заменяют текущую, дельты прибавляются.
    ///
    /// Вход: нет. Выход: нет.
    /// Зависимости: [`decode_entry`]. Побочные эффекты: паника на обрезанной таблице и после done.
    pub fn advance(&mut self) {
        assert!(!self.done(), "advance завершённого итератора таблицы позиций");
        let mut filter_satisfied = false;
        while !self.done() && !filter_satisfied {
            if self.index_ as usize >= self.bytes_.len() {
                self.index_ = K_DONE;
            } else {
                let mut index = self.index_ as usize;
                let (tmp, absolute) = decode_entry(self.bytes_, &mut index);
                self.index_ = index as i32;
                if absolute {
                    self.current_.source_position = tmp.source_position;
                    self.current_.code_offset += tmp.code_offset;
                    self.current_.is_statement = tmp.is_statement;
                    self.current_.is_breakable = tmp.is_breakable;
                } else {
                    self.current_.code_offset += tmp.code_offset;
                    self.current_.source_position += tmp.source_position;
                    self.current_.is_statement = tmp.is_statement;
                    self.current_.is_breakable = tmp.is_breakable;
                }
                let external = self.current_.source_position & 1 != 0;
                filter_satisfied = self.iteration_filter_ == IterationFilter::All
                    || (self.iteration_filter_ == IterationFilter::JavaScriptOnly && !external)
                    || (self.iteration_filter_ == IterationFilter::ExternalOnly && external);
            }
        }
    }

    /// Завершён ли итератор (index равен кDone-сентинелу).
    ///
    /// Вход: нет. Выход: признак завершения. Зависимости: нет. Побочные эффекты: нет.
    pub const fn done(&self) -> bool {
        self.index_ == K_DONE
    }

    /// Code offset текущей записи (DCHECK !done оригинала как assert).
    ///
    /// Вход: нет. Выход: смещение кода. Зависимости: нет. Побочные эффекты: паника после done.
    pub fn code_offset(&self) -> i32 {
        assert!(!self.done(), "code_offset завершённого итератора");
        self.current_.code_offset
    }

    /// Сырая source-позиция текущей записи.
    ///
    /// Вход: нет. Выход: raw позиции. Зависимости: нет. Побочные эффекты: паника после done.
    pub fn source_position_raw(&self) -> i64 {
        assert!(!self.done(), "source_position завершённого итератора");
        self.current_.source_position
    }

    /// Statement ли текущая запись.
    ///
    /// Вход: нет. Выход: признак statement. Зависимости: нет. Побочные эффекты: паника после done.
    pub fn is_statement(&self) -> bool {
        assert!(!self.done(), "is_statement завершённого итератора");
        self.current_.is_statement
    }

    /// Breakable ли текущая запись.
    ///
    /// Вход: нет. Выход: признак breakable. Зависимости: нет. Побочные эффекты: паника после done.
    pub fn is_breakable(&self) -> bool {
        assert!(!self.done(), "is_breakable завершённого итератора");
        self.current_.is_breakable
    }

    /// Снимает состояние итератора (GetState эталона).
    ///
    /// Вход: нет. Выход: снимок состояния. Зависимости: нет. Побочные эффекты: нет.
    pub fn get_state(&self) -> IndexAndPositionState {
        IndexAndPositionState {
            index_: self.index_,
            position_: self.current_,
            iteration_filter_: self.iteration_filter_,
            function_entry_filter_: self.function_entry_filter_,
        }
    }

    /// Восстанавливает состояние итератора (RestoreState эталона).
    ///
    /// Вход: `state`. Выход: нет. Зависимости: нет. Побочные эффекты: заменяет состояние.
    pub fn restore_state(&mut self, state: IndexAndPositionState) {
        self.index_ = state.index_;
        self.current_ = state.position_;
        self.iteration_filter_ = state.iteration_filter_;
        self.function_entry_filter_ = state.function_entry_filter_;
    }
}

/// Последняя позиция исходника перед смещением кода
/// (WasmCode::GetSourcePositionBefore эталона).
///
/// Вход: закодированная таблица позиций и смещение кода. Выход: сырая
/// позиция исходника (0, если записей перед смещением нет).
/// Зависимости: [`SourcePositionTableIterator`].
/// Побочных эффектов нет; обёртка WasmCode остаётся вызывающему слою.
pub fn get_source_position_before(source_positions: &[u8], code_offset: i32) -> i64 {
    let mut iterator = SourcePositionTableIterator::new(
        source_positions,
        IterationFilter::JavaScriptOnly,
        FunctionEntryFilter::SkipFunctionEntry,
    );
    let mut position = 0;
    while !iterator.done() && iterator.code_offset() < code_offset {
        position = iterator.source_position_raw();
        iterator.advance();
    }
    position
}

#[cfg(test)]
mod tests {
    use super::super::source_position_offsets::get_source_offset_before;
    use super::super::source_position_table::*;

    /// Проверяет varint-кодирование и zig-zag round-trip.
    #[test]
    fn varint_round_trip() {
        let mut bytes: Vec<u8> = Vec::new();
        encode_uint(&mut bytes, 0);
        encode_uint(&mut bytes, 127);
        encode_uint(&mut bytes, 128);
        encode_uint(&mut bytes, 300);
        encode_uint(&mut bytes, u32::MAX);
        let mut index = 0usize;
        assert_eq!(decode_uint(&bytes, &mut index), 0);
        assert_eq!(decode_uint(&bytes, &mut index), 127);
        assert_eq!(decode_uint(&bytes, &mut index), 128);
        assert_eq!(decode_uint(&bytes, &mut index), 300);
        assert_eq!(decode_uint(&bytes, &mut index), u32::MAX);
        assert_eq!(index, bytes.len());
        let mut ints: Vec<u8> = Vec::new();
        encode_int_i64(&mut ints, 0);
        encode_int_i64(&mut ints, -1);
        encode_int_i64(&mut ints, 1);
        encode_int_i64(&mut ints, -64);
        encode_int_i64(&mut ints, 63);
        encode_int_i64(&mut ints, -1_000_000);
        encode_int_i64(&mut ints, i64::MAX);
        let mut index = 0usize;
        assert_eq!(decode_int_i64(&ints, &mut index), 0);
        assert_eq!(decode_int_i64(&ints, &mut index), -1);
        assert_eq!(decode_int_i64(&ints, &mut index), 1);
        assert_eq!(decode_int_i64(&ints, &mut index), -64);
        assert_eq!(decode_int_i64(&ints, &mut index), 63);
        assert_eq!(decode_int_i64(&ints, &mut index), -1_000_000);
        assert_eq!(decode_int_i64(&ints, &mut index), i64::MAX);
        assert_eq!(index, ints.len());
    }

    /// Проверяет билдер и итератор с фильтрами и FunctionEntry-пропуском.
    #[test]
    fn builder_and_iterator_round_trip() {
        assert_eq!(K_FUNCTION_ENTRY_BYTECODE_OFFSET, -1);
        assert_eq!(IterationFilter::JavaScriptOnly.value(), 0);
        assert_eq!(IterationFilter::ExternalOnly.value(), 1);
        assert_eq!(IterationFilter::All.value(), 2);
        let mut builder = SourcePositionTableBuilder::new();
        builder.add_entry(PositionTableEntry {
            source_position: 0,
            code_offset: K_FUNCTION_ENTRY_BYTECODE_OFFSET,
            is_statement: true,
            is_breakable: true,
        });
        builder.add_position(0, 100, true, true);
        builder.add_position(5, 150, false, true);
        // Внешняя позиция: младший бит сырого значения равен 1.
        builder.add_position(9, 201, false, false);
        builder.add_position(12, 160, true, true);
        let bytes = builder.to_bytes();
        // Все записи без пропуска FunctionEntry.
        let mut it = SourcePositionTableIterator::new(
            &bytes,
            IterationFilter::All,
            FunctionEntryFilter::DontSkipFunctionEntry,
        );
        assert!(!it.done());
        assert_eq!(it.code_offset(), -1);
        it.advance();
        assert_eq!((it.code_offset(), it.source_position_raw(), it.is_statement()), (0, 100, true));
        it.advance();
        assert_eq!((it.code_offset(), it.source_position_raw(), it.is_statement(), it.is_breakable()), (5, 150, false, true));
        it.advance();
        assert_eq!((it.code_offset(), it.source_position_raw(), it.is_breakable()), (9, 201, false));
        it.advance();
        assert_eq!((it.code_offset(), it.source_position_raw()), (12, 160));
        it.advance();
        assert!(it.done());
        // Пропуск FunctionEntry по умолчанию.
        let it = SourcePositionTableIterator::new(&bytes, IterationFilter::All, FunctionEntryFilter::SkipFunctionEntry);
        assert_eq!(it.code_offset(), 0);
        // Только JS пропускает внешнюю запись.
        let mut it = SourcePositionTableIterator::new(
            &bytes,
            IterationFilter::JavaScriptOnly,
            FunctionEntryFilter::DontSkipFunctionEntry,
        );
        let mut offsets: Vec<i32> = Vec::new();
        while !it.done() {
            offsets.push(it.code_offset());
            it.advance();
        }
        assert_eq!(offsets, vec![-1, 0, 5, 12]);
        // Только внешние записи.
        let mut it = SourcePositionTableIterator::new(
            &bytes,
            IterationFilter::ExternalOnly,
            FunctionEntryFilter::DontSkipFunctionEntry,
        );
        assert_eq!(it.code_offset(), 9);
        assert_eq!(it.source_position_raw(), 201);
        it.advance();
        assert!(it.done());
        // Состояние итератора сохраняется и восстанавливается.
        let mut it = SourcePositionTableIterator::new(
            &bytes,
            IterationFilter::All,
            FunctionEntryFilter::DontSkipFunctionEntry,
        );
        it.advance();
        let state = it.get_state();
        it.advance();
        assert_eq!(it.code_offset(), 5);
        it.restore_state(state);
        assert_eq!(it.code_offset(), 0);
        // Пустая таблица сразу done.
        let empty: [u8; 0] = [];
        let it = SourcePositionTableIterator::new(&empty, IterationFilter::All, FunctionEntryFilter::DontSkipFunctionEntry);
        assert!(it.done());
    }

    /// Проверяет панику декодера на обрезанной таблице.
    #[test]
    #[should_panic]
    fn decode_truncated_table_panics() {
        let bytes = [0x80u8];
        let mut index = 0usize;
        let _ = decode_uint(&bytes, &mut index);
    }

    /// Позиция перед смещением: границы записей и отсутствие подходящих;
    /// FunctionEntry и внешние позиции пропускаются.
    #[test]
    fn source_position_before_offset() {
        let mut builder = SourcePositionTableBuilder::new();
        builder.add_entry(PositionTableEntry {
            source_position: 0,
            code_offset: K_FUNCTION_ENTRY_BYTECODE_OFFSET,
            is_statement: true,
            is_breakable: true,
        });
        builder.add_position(0, 100, true, true);
        builder.add_position(5, 150, false, true);
        builder.add_position(9, 201, false, false);
        let bytes = builder.to_bytes();
        assert_eq!(get_source_position_before(&bytes, -1), 0);
        assert_eq!(get_source_position_before(&bytes, 0), 0);
        assert_eq!(get_source_position_before(&bytes, 1), 100);
        assert_eq!(get_source_position_before(&bytes, 5), 100);
        assert_eq!(get_source_position_before(&bytes, 6), 150);
        // Внешняя запись 9 отфильтрована.
        assert_eq!(get_source_position_before(&bytes, 10), 150);
        assert_eq!(get_source_offset_before(&bytes, 6), 74);
    }

}
