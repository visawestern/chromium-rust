//! Проводной формат Mojom: упаковка полей структур и чтение/запись кадров.
//!
//! Реализация следует `mojo/docs/wire_format_spec.md` и алгоритму
//! `mojo/public/tools/mojom/mojom/generate/pack.py` эталона R0:
//! поля пакуются в порядке ординалов по earliest-fit, bool — битфилдами,
//! хвост структуры кратен 8 байтам, вложенные структуры и массивы —
//! указателями uint64 в хвосте охватывающей структуры.

/// Раскладка одного упакованного поля: смещение от тела структуры и бит (для bool).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldLayout {
    /// Смещение от начала тела структуры (после 8-байтного заголовка).
    pub offset: usize,
    /// Номер бита для bool-полей; 0 для остальных.
    pub bit: u8,
}

/// Паддинг до кратности `alignment` от начала структуры.
///
/// Вход: `offset`; `alignment`.
/// Выход: число байт паддинга.
/// Зависимости: нет. Побочные эффекты: нет.
fn pad(offset: usize, alignment: usize) -> usize {
    (alignment - (offset % alignment)) % alignment
}

/// Раскладывает поля структуры по алгоритму упаковки Mojom.
///
/// Вход: `fields` — (размер, выравнивание, is_bool) в порядке ординалов;
/// nullable-листовые поля разворачиваются вызывающим в пару (bool, значение).
/// Выход: (раскладка полей в исходном порядке, размер тела с паддингом до 8).
/// Зависимости: нет. Побочные эффекты: нет.
pub fn pack_layout(fields: &[(usize, usize, bool)]) -> (Vec<FieldLayout>, usize) {
    if fields.is_empty() {
        return (Vec::new(), 0);
    }
    // placed: (индекс поля, раскладка) в порядке возрастания смещения.
    let mut placed: Vec<(usize, FieldLayout)> = Vec::new();
    let offset_of = |placed: &[(usize, FieldLayout)], idx: usize| placed.iter().find(|(i, _)| *i == idx).unwrap().1;
    for (idx, (size, align, is_bool)) in fields.iter().enumerate() {
        if idx == 0 {
            placed.push((0, FieldLayout { offset: 0, bit: 0 }));
            continue;
        }
        let mut done = false;
        for slot in 1..placed.len() {
            let prev_idx = placed[slot - 1].0;
            let prev = offset_of(&placed, prev_idx);
            let (cand_offset, cand_bit) = if *is_bool && fields[prev_idx].2 && prev.bit < 7 {
                (prev.offset, prev.bit + 1)
            } else {
                let end = prev.offset + fields[prev_idx].0;
                (end + pad(end, *align), 0)
            };
            let next_offset = placed[slot].1.offset;
            if cand_offset + size <= next_offset {
                placed.insert(slot, (idx, FieldLayout { offset: cand_offset, bit: cand_bit }));
                done = true;
                break;
            }
        }
        if !done {
            let prev_idx = placed[placed.len() - 1].0;
            let prev = offset_of(&placed, prev_idx);
            let (off, bit) = if *is_bool && fields[prev_idx].2 && prev.bit < 7 {
                (prev.offset, prev.bit + 1)
            } else {
                let end = prev.offset + fields[prev_idx].0;
                (end + pad(end, *align), 0)
            };
            placed.push((idx, FieldLayout { offset: off, bit }));
        }
    }
    let mut out = vec![FieldLayout { offset: 0, bit: 0 }; fields.len()];
    let mut max_end = 0;
    for (idx, layout) in &placed {
        out[*idx] = *layout;
        max_end = max_end.max(layout.offset + fields[*idx].0);
    }
    (out, max_end + pad(max_end, 8))
}

/// Писатель кадра структуры: заголовок, тело с патчами указателей, хвост.
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    /// Создаёт пустой писатель.
    ///
    /// Вход: нет.
    /// Выход: писатель.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn new() -> Self {
        Writer { buf: Vec::new() }
    }

    /// Начинает структуру: резервирует заголовок 8 байт и тело нулями.
    ///
    /// Вход: `payload` — размер тела после упаковки.
    /// Выход: абсолютное смещение начала структуры в буфере.
    /// Зависимости: нет. Побочные эффекты: рост буфера.
    pub fn begin_struct(&mut self, payload: usize) -> usize {
        let start = self.buf.len();
        self.buf.resize(start + 8 + payload, 0);
        start
    }

    /// Завершает структуру: пишет размер (заголовок+тело) и версию 0.
    ///
    /// Вход: `start` — начало структуры; `payload` — размер тела.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: запись заголовка.
    pub fn finish_struct(&mut self, start: usize, payload: usize) {
        let total = (8 + payload) as u32;
        self.write_u32_at(start, total);
        self.write_u32_at(start + 4, 0);
    }

    /// Дописывает хвост по выравниванию 8 и возвращает его начало.
    ///
    /// Вход: `data` — закодированные вложенные данные.
    /// Выход: абсолютное смещение начала хвостового элемента.
    /// Зависимости: нет. Побочные эффекты: рост буфера.
    pub fn append_tail(&mut self, data: &[u8]) -> usize {
        let pad = pad(self.buf.len(), 8);
        self.buf.resize(self.buf.len() + pad, 0);
        let start = self.buf.len();
        self.buf.extend_from_slice(data);
        start
    }

    /// Пишет 4 байта по абсолютному смещению.
    pub fn write_u32_at(&mut self, pos: usize, v: u32) {
        self.buf[pos..pos + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// Пишет 8 байт по абсолютному смещению.
    pub fn write_u64_at(&mut self, pos: usize, v: u64) {
        self.buf[pos..pos + 8].copy_from_slice(&v.to_le_bytes());
    }

    /// Пишет целое по смещению относительно начала структуры.
    pub fn write_i64_at(&mut self, pos: usize, v: i64) {
        self.write_u64_at(pos, v as u64);
    }

    /// Пишет вещественное по смещению относительно начала структуры.
    pub fn write_f64_at(&mut self, pos: usize, v: f64) {
        self.write_u64_at(pos, v.to_bits());
    }

    /// Пишет байты по абсолютному смещению (буфер уже зарезервирован).
    pub fn write_bytes_at(&mut self, pos: usize, bytes: &[u8]) {
        self.buf[pos..pos + bytes.len()].copy_from_slice(bytes);
    }

    /// Пишет bool битом по смещению и номеру бита.
    pub fn write_bool_at(&mut self, pos: usize, bit: u8, v: bool) {
        if v {
            self.buf[pos] |= 1 << bit;
        }
    }

    /// Ставит указатель: смещение от места указателя до цели.
    ///
    /// Вход: `field_pos` — абсолютное смещение поля-указателя; `target` —
    /// абсолютное начало хвостовых данных.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: запись указателя.
    pub fn patch_pointer(&mut self, field_pos: usize, target: usize) {
        let offset = (target - field_pos) as u64;
        self.write_u64_at(field_pos, offset);
    }

    /// Забирает готовый буфер.
    ///
    /// Вход: нет.
    /// Выход: байты кадра.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn into_vec(self) -> Vec<u8> {
        self.buf
    }
}

impl Default for Writer {
    /// Создаёт пустой писатель (как [`Writer::new`]).
    fn default() -> Self {
        Self::new()
    }
}

/// Кодирует массив байт (строку): заголовок (размер без хвостового паддинга, длина) и данные.
///
/// Вход: `data`.
/// Выход: байты массива без завершающего паддинга (его добавляет хвост при дописывании).
/// Зависимости: нет. Побочные эффекты: нет.
pub fn encode_byte_array(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + data.len());
    out.extend_from_slice(&((8 + data.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out
}

/// Читатель кадра с проверками границ.
pub struct Reader<'a> {
    buf: &'a [u8],
}

impl<'a> Reader<'a> {
    /// Создаёт читатель по байтам кадра структуры.
    ///
    /// Вход: `buf`.
    /// Выход: читатель.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn new(buf: &'a [u8]) -> Self {
        Reader { buf }
    }

    /// Проверяет заголовок структуры: размер не меньше заголовка+тела, версия 0.
    ///
    /// Вход: `start` — начало структуры; `payload` — ожидаемый размер тела.
    /// Выход: успех или None при нарушении.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn check_struct(&self, start: usize, payload: usize) -> Option<()> {
        let total = 8 + payload;
        if self.u32_at(start)? as usize != total {
            return None;
        }
        if self.u32_at(start + 4)? != 0 {
            return None;
        }
        Some(())
    }

    /// Читает u32 по абсолютному смещению.
    pub fn u32_at(&self, pos: usize) -> Option<u32> {
        self.buf
            .get(pos..pos + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    }

    /// Читает u64 по абсолютному смещению.
    pub fn u64_at(&self, pos: usize) -> Option<u64> {
        self.buf
            .get(pos..pos + 8)
            .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
    }

    /// Читает i64 по абсолютному смещению.
    pub fn i64_at(&self, pos: usize) -> Option<i64> {
        self.u64_at(pos).map(|v| v as i64)
    }

    /// Читает i32 по абсолютному смещению.
    pub fn i32_at(&self, pos: usize) -> Option<i32> {
        self.u32_at(pos).map(|v| v as i32)
    }

    /// Читает u16 по абсолютному смещению.
    pub fn u16_at(&self, pos: usize) -> Option<u16> {
        self.buf
            .get(pos..pos + 2)
            .map(|b| u16::from_le_bytes(b.try_into().unwrap()))
    }

    /// Читает i16 по абсолютному смещению.
    pub fn i16_at(&self, pos: usize) -> Option<i16> {
        self.u16_at(pos).map(|v| v as i16)
    }

    /// Читает u8 по абсолютному смещению.
    pub fn u8_at(&self, pos: usize) -> Option<u8> {
        self.buf.get(pos).copied()
    }

    /// Читает i8 по абсолютному смещению.
    pub fn i8_at(&self, pos: usize) -> Option<i8> {
        self.u8_at(pos).map(|v| v as i8)
    }

    /// Читает f32 по абсолютному смещению.
    pub fn f32_at(&self, pos: usize) -> Option<f32> {
        self.u32_at(pos).map(f32::from_bits)
    }

    /// Читает f64 по абсолютному смещению.
    pub fn f64_at(&self, pos: usize) -> Option<f64> {
        self.u64_at(pos).map(f64::from_bits)
    }

    /// Читает bool бит по смещению и номеру бита.
    pub fn bool_at(&self, pos: usize, bit: u8) -> Option<bool> {
        self.buf.get(pos).map(|b| (b >> bit) & 1 == 1)
    }

    /// Возвращает под-срез по указателю из поля (нуль-указатель — None).
    ///
    /// Вход: `field_pos` — абсолютное смещение поля-указателя.
    /// Выход: остаток буфера от цели указателя.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn slice_at(&self, field_pos: usize) -> Option<&'a [u8]> {
        let offset = self.u64_at(field_pos)? as usize;
        if offset == 0 {
            return None;
        }
        self.buf.get(field_pos.checked_add(offset)?..)
    }

    /// Читает массив байт по указателю из поля: заголовок и тело с проверками.
    ///
    /// Вход: `field_pos` — абсолютное смещение поля-указателя.
    /// Выход: байтовое тело массива.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn byte_array_at(&self, field_pos: usize) -> Option<Vec<u8>> {
        let offset = self.u64_at(field_pos)? as usize;
        if offset == 0 {
            return None;
        }
        let start = field_pos.checked_add(offset)?;
        let num_bytes = self.u32_at(start)? as usize;
        let count = self.u32_at(start + 4)? as usize;
        if num_bytes < 8 || num_bytes != 8 + count {
            return None;
        }
        self.buf.get(start + 8..start + 8 + count).map(|b| b.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяет упаковку примера из спецификации проводного формата.
    #[test]
    fn packs_spec_example() {
        // u8, u64, u16, bool, u16, u32, bool — канонический пример из pack.py дока.
        let fields = [
            (1usize, 1usize, false),
            (8, 8, false),
            (2, 2, false),
            (1, 1, true),
            (2, 2, false),
            (4, 4, false),
            (1, 1, true),
        ];
        let (layout, payload) = pack_layout(&fields);
        assert_eq!(payload, 24);
        assert_eq!(layout[0].offset, 0); // n8
        assert_eq!(layout[2].offset, 2); // n16_1 в дыре после bitfield-байта
        assert_eq!(layout[3].offset, 1); // b1 в bitfield
        assert_eq!(layout[3].bit, 0);
        assert_eq!(layout[6].offset, 1); // b2 в том же bitfield
        assert_eq!(layout[6].bit, 1);
        assert_eq!(layout[4].offset, 4); // n16_2
        assert_eq!(layout[1].offset, 8); // n64
        assert_eq!(layout[5].offset, 16); // n32
    }

    /// Проверяет круг записи и чтения кадра с хвостовой строкой.
    #[test]
    fn struct_roundtrip_with_tail_string() {
        let mut w = Writer::new();
        let start = w.begin_struct(16);
        w.write_u32_at(start + 8, 7);
        let tail = w.append_tail(&encode_byte_array(b"hi"));
        w.patch_pointer(start + 8 + 8, tail);
        w.finish_struct(start, 16);
        let bytes = w.into_vec();
        let r = Reader::new(&bytes);
        assert!(r.check_struct(0, 16).is_some());
        assert_eq!(r.u32_at(8), Some(7));
        assert_eq!(r.byte_array_at(16).as_deref(), Some(&b"hi"[..]));
    }
}
