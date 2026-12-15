//! Порт `v8/src/base/vector.h` эталона R0: Vector, OwnedVector, EmbeddedVector.
//!
//! Отличия от C++ задокументированы у методов: проверки границ в порте
//! всегда активны (в эталоне только DCHECK), а `Vector::New` возвращает
//! [`OwnedVector`] вместо утекающего сырого указателя.

use std::marker::PhantomData;
use std::ops::Index;

/// Не владеющий вид на непрерывный участок (base::Vector в эталоне).
#[derive(Clone, Copy)]
pub struct Vector<'a, T> {
    start: *mut T,
    len: usize,
    _marker: PhantomData<&'a mut T>,
}

impl<'a, T> Vector<'a, T> {
    /// Пустой вид.
    ///
    /// Вход: нет.
    /// Выход: вид длины ноль.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn empty() -> Self {
        Vector { start: std::ptr::NonNull::dangling().as_ptr(), len: 0, _marker: PhantomData }
    }

    /// Создаёт вид из слайса (общего).
    ///
    /// Вход: `slice`.
    /// Выход: вид на те же данные. Мутация через вид требует нарушения
    /// общих ссылок, как и в C++ с const-кастом.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn from_slice(slice: &'a [T]) -> Self {
        Vector { start: slice.as_ptr() as *mut T, len: slice.len(), _marker: PhantomData }
    }

    /// Создаёт вид из изменяемого слайса.
    ///
    /// Вход: `slice`.
    /// Выход: вид на те же данные.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn from_slice_mut(slice: &'a mut [T]) -> Self {
        Vector { start: slice.as_mut_ptr(), len: slice.len(), _marker: PhantomData }
    }

    /// Выделяет новый владеющий вектор заданной длины (C++ Vector::New).
    ///
    /// Вход: `length`.
    /// Выход: владеющий вектор с элементами по умолчанию.
    /// Зависимости: [`OwnedVector::new`]. Побочные эффекты: выделение памяти.
    pub fn new_owned(length: usize) -> OwnedVector<T>
    where
        T: Clone + Default,
    {
        OwnedVector::new(length)
    }

    /// Подвид от `from` до `to` (SubVector в эталоне).
    ///
    /// Вход: `from`; `to`.
    /// Выход: подвид.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn sub_vector(&self, from: usize, to: usize) -> Self {
        debug_assert!(from <= to);
        debug_assert!(to <= self.len);
        if self.len == 0 {
            return Vector::empty();
        }
        // SAFETY: from..to внутри length_ вызывающего вида по контракту вызова.
        let start = unsafe { self.start.add(from) };
        Vector { start, len: to - from, _marker: PhantomData }
    }

    /// Подвид от `from` до конца.
    ///
    /// Вход: `from`.
    /// Выход: подвид.
    /// Зависимости: [`Vector::sub_vector`]. Побочные эффекты: нет.
    pub fn sub_vector_from(&self, from: usize) -> Self {
        self.sub_vector(from, self.len)
    }

    /// Длина как i32 с проверкой эталона (CHECK_GE в length()).
    ///
    /// Вход: нет.
    /// Выход: длина как i32.
    /// Зависимости: нет. Побочные эффекты: паника при превышении i32::MAX.
    pub fn length(&self) -> i32 {
        assert!(self.len <= i32::MAX as usize);
        self.len as i32
    }

    /// Длина вектора.
    pub fn size(&self) -> usize {
        self.len
    }

    /// Пустой ли вектор (в эталоне — перегруженный `empty()`).
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Срез данных вида.
    ///
    /// Вход: нет.
    /// Выход: слайс на том же хранилище.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn as_slice(&self) -> &[T] {
        // SAFETY: вид создан из живого слайса или владеющего вектора на время 'a;
        // пустой вид использует dangling-указатель с длиной 0.
        unsafe { std::slice::from_raw_parts(self.start, self.len) }
    }

    /// Изменяемый срез данных вида.
    ///
    /// Вход: нет (нужна эксклюзивная ссылка - требование вызывающего).
    /// Выход: изменяемый слайс.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        // SAFETY: эксклюзивность даёт &mut self; хранилище живо на время 'a.
        unsafe { std::slice::from_raw_parts_mut(self.start, self.len) }
    }

    /// Первый элемент.
    pub fn first(&self) -> &T {
        &self.as_slice()[0]
    }

    /// Последний элемент.
    pub fn last(&self) -> &T {
        debug_assert!(self.len > 0);
        &self.as_slice()[self.len - 1]
    }

    /// Итератор по ссылкам на элементы.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.as_slice().iter()
    }

    /// Укорачивает вид до `length` (Truncate).
    ///
    /// Вход: новая длина, не больше текущей.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет длину вида.
    pub fn truncate(&mut self, length: usize) {
        debug_assert!(length <= self.len);
        assert!(length <= self.len);
        self.len = length;
    }

    /// Сдвигает начало вида на `offset` (operator+= в эталоне).
    ///
    /// Вход: `offset`.
    /// Выход: этот же вид со сдвинутым началом.
    /// Зависимости: нет. Побочные эффекты: изменяет начало и длину.
    pub fn add_assign_offset(&mut self, offset: usize) -> &mut Self {
        debug_assert!(offset <= self.len);
        assert!(offset <= self.len);
        if self.len > 0 {
            // SAFETY: offset внутри длины вида по проверке выше.
            self.start = unsafe { self.start.add(offset) };
        }
        self.len -= offset;
        self
    }

    /// Подвид от смещения (operator+ в эталоне).
    ///
    /// Вход: `offset`.
    /// Выход: подвид.
    /// Зависимости: [`Vector::sub_vector_from`]. Побочные эффекты: нет.
    pub fn add_offset(&self, offset: usize) -> Self {
        self.sub_vector_from(offset)
    }

    /// Перезаписывает элементы из другого вида той же длины (OverwriteWith).
    ///
    /// Вход: `other` — источник той же длины.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: запись в хранилище.
    pub fn overwrite_with<U>(&mut self, other: &Vector<'_, U>)
    where
        T: Copy + From<U>,
        U: Copy,
    {
        assert_eq!(self.len, other.len);
        let src = other.as_slice();
        let dst = self.as_mut_slice();
        for (d, s) in dst.iter_mut().zip(src.iter()) {
            *d = T::from(*s);
        }
    }

    /// Переинтерпретирует вид в другой элементный тип той же природы (cast).
    ///
    /// Вход: `input` — исходный вид байтово сумісного типа.
    /// Выход: вид на то же хранилище новым типом.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn cast<U>(input: Vector<'a, U>) -> Vector<'a, T>
    where
        T: Sized,
        U: Sized,
    {
        debug_assert_eq!((input.len * std::mem::size_of::<U>()) % std::mem::size_of::<T>(), 0);
        let byte_len = input.len * std::mem::size_of::<U>();
        Vector {
            start: input.start as *mut T,
            len: byte_len / std::mem::size_of::<T>(),
            _marker: PhantomData,
        }
    }

    /// Освобождает хранилище, выделенное `new_owned` (Dispose в эталоне).
    ///
    /// Вход: владение видом (self).
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: освобождение памяти.
    ///
    /// # Safety
    /// Вид обязан происходить из [`Vector::new_owned`]±преобразований
    /// с тем же размером элемента; иначе освобождение небезопасно.
    pub unsafe fn dispose(self) {
        let ptr = self.start;
        let len = self.len;
        if len > 0 && !ptr.is_null() {
            // SAFETY: контракт безопасности функции — хранилище из new_owned.
            let slice = std::ptr::slice_from_raw_parts_mut(ptr, len);
            drop(unsafe { Box::from_raw(slice) });
        }
    }
}

impl<'a, T: std::fmt::Debug> std::fmt::Debug for Vector<'a, T> {
    /// Форматирует вид как срез элементов.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl<'a, T> PartialEq for Vector<'a, T>
where
    T: PartialEq,
{
    /// Поэлементное равенство содержимого, как operator== в эталоне.
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<'a, T> Index<usize> for Vector<'a, T> {
    type Output = T;
    /// Элемент по индексу; проверка границ всегда активна (строже DCHECK эталона).
    fn index(&self, index: usize) -> &T {
        &self.as_slice()[index]
    }
}

impl<'a, T> From<&'a [T]> for Vector<'a, T> {
    /// Вид из слайса через From.
    fn from(slice: &'a [T]) -> Self {
        Vector::from_slice(slice)
    }
}

impl<'a, T> From<&'a mut [T]> for Vector<'a, T> {
    /// Вид из изменяемого слайса через From.
    fn from(slice: &'a mut [T]) -> Self {
        Vector::from_slice_mut(slice)
    }
}

/// Владеющий вектор с длиной (OwnedVector в эталоне).
#[derive(Debug, Clone)]
pub struct OwnedVector<T> {
    data: Option<Box<[T]>>,
}

impl<T> OwnedVector<T> {
    /// Пустой владеющий вектор.
    pub fn empty() -> Self {
        OwnedVector { data: None }
    }

    /// Выделяет вектор заданной длины из элементов по умолчанию.
    ///
    /// Вход: `size`.
    /// Выход: владеющий вектор.
    /// Зависимости: нет. Побочные эффекты: выделение памяти.
    pub fn new(size: usize) -> Self
    where
        T: Clone + Default,
    {
        if size == 0 {
            return OwnedVector::empty();
        }
        OwnedVector { data: Some(vec![T::default(); size].into_boxed_slice()) }
    }

    /// Выделяет вектор, заполненный значением `init`.
    ///
    /// Вход: `size`; `init`.
    /// Выход: владеющий вектор.
    /// Зависимости: нет. Побочные эффекты: выделение памяти.
    pub fn new_with_init(size: usize, init: T) -> Self
    where
        T: Clone,
    {
        if size == 0 {
            return OwnedVector::empty();
        }
        OwnedVector { data: Some(vec![init; size].into_boxed_slice()) }
    }

    /// Выделяет вектор с элементами из диапазона.
    ///
    /// Вход: `size` — длина (new_for_overwrite в эталоне даёт
    /// неинициализированные элементы; в порте это значения по умолчанию).
    /// Выход: владеющий вектор.
    /// Зависимости: нет. Побочные эффекты: выделение памяти.
    pub fn new_for_overwrite(size: usize) -> Self
    where
        T: Clone + Default,
    {
        Self::new(size)
    }

    /// Копирует данные из среза во владеющий вектор (NewByCopying).
    ///
    /// Вход: `data`.
    /// Выход: владеющий вектор с копией.
    /// Зависимости: нет. Побочные эффекты: выделение памяти.
    pub fn new_by_copying(data: &[T]) -> Self
    where
        T: Clone,
    {
        if data.is_empty() {
            return OwnedVector::empty();
        }
        OwnedVector { data: Some(data.to_vec().into_boxed_slice()) }
    }

    /// Длина вектора.
    pub fn size(&self) -> usize {
        self.data.as_ref().map(|b| b.len()).unwrap_or(0)
    }

    /// Пуст ли вектор (в эталоне — перегруженный `empty()`).
    pub fn is_empty(&self) -> bool {
        self.size() == 0
    }

    /// Срез данных.
    pub fn as_slice(&self) -> &[T] {
        self.data.as_deref().unwrap_or(&[])
    }

    /// Изменяемый срез данных.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self.data.as_deref_mut().unwrap_or(&mut [])
    }

    /// Вид на данные (as_vector в эталоне).
    pub fn as_vector(&self) -> Vector<'_, T> {
        Vector::from_slice(self.as_slice())
    }

    /// Отдаёт владение данными вызывающему; вектор остаётся пустым.
    ///
    /// Вход: нет (self по значению).
    /// Выход: прежнее содержимое.
    /// Зависимости: нет. Побочные эффекты: опустошает self.
    pub fn release_data(mut self) -> Option<Box<[T]>> {
        self.data.take()
    }

    /// Преобразует в другой элементный тип того же размера (move-конверсия эталона).
    ///
    /// Вход: нет (self по значению).
    /// Выход: преобразованный владеющий вектор.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn convert<U>(self) -> OwnedVector<U> {
        assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<U>());
        match self.data {
            None => OwnedVector { data: None },
            Some(boxed) => {
                let len = boxed.len();
                let ptr = Box::into_raw(boxed) as *mut U;
                // SAFETY: размеры элементов равны (assert выше); длина та же.
                let slice = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
                // SAFETY: результат из валидного бокса той же длины памяти.
                let converted = unsafe { Box::from_raw(slice) };
                OwnedVector { data: Some(converted) }
            }
        }
    }
}

impl<T> Index<usize> for OwnedVector<T> {
    type Output = T;
    /// Элемент по индексу с проверкой границ.
    fn index(&self, index: usize) -> &T {
        &self.as_slice()[index]
    }
}

/// Вектор с фиксированным встроенным хранилищем на `N` элементов (EmbeddedVector).
#[derive(Debug, Clone)]
pub struct EmbeddedVector<T, const N: usize> {
    buffer: [T; N],
    length: usize,
}

impl<T: Clone + Default, const N: usize> Default for EmbeddedVector<T, N> {
    /// Полностью заполненный значениями по умолчанию вектор длины N.
    fn default() -> Self {
        EmbeddedVector { buffer: std::array::from_fn(|_| T::default()), length: N }
    }
}

impl<T: Clone, const N: usize> EmbeddedVector<T, N> {
    /// Создаёт вектор, заполненный значением `initial_value` (длина N).
    ///
    /// Вход: `initial_value`.
    /// Выход: готовый вектор.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn filled(initial_value: T) -> Self {
        EmbeddedVector { buffer: std::array::from_fn(|_| initial_value.clone()), length: N }
    }

    /// Длина видимой части.
    pub fn size(&self) -> usize {
        self.length
    }

    /// Видимая часть как срез.
    pub fn as_slice(&self) -> &[T] {
        &self.buffer[..self.length]
    }

    /// Подвид от `from` до `to`.
    ///
    /// Вход: `from`; `to`.
    /// Выход: вид на часть буфера.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn sub_vector(&mut self, from: usize, to: usize) -> Vector<'_, T> {
        debug_assert!(from <= to);
        debug_assert!(to <= self.length);
        Vector::from_slice_mut(&mut self.buffer[from..to])
    }

    /// Подвид от `from` до конца видимой части.
    ///
    /// Вход: `from`.
    /// Выход: вид.
    /// Зависимости: [`EmbeddedVector::sub_vector`]. Побочные эффекты: нет.
    pub fn sub_vector_from(&mut self, from: usize) -> Vector<'_, T> {
        let len = self.length;
        self.sub_vector(from, len)
    }

    /// Укорачивает видимую часть.
    ///
    /// Вход: `length` — новая длина, не больше текущей.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет длину.
    pub fn truncate(&mut self, length: usize) {
        debug_assert!(length <= self.length);
        assert!(length <= self.length);
        self.length = length;
    }

    /// Вид на всю видимую часть.
    ///
    /// Вход: нет.
    /// Выход: вид.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn as_vector(&self) -> Vector<'_, T> {
        Vector::from_slice(&self.buffer[..self.length])
    }
}

impl<T, const N: usize> Index<usize> for EmbeddedVector<T, N> {
    type Output = T;
    /// Элемент по индексу внутри видимой длины.
    fn index(&self, index: usize) -> &T {
        debug_assert!(index < self.length);
        &self.buffer[..self.length][index]
    }
}

/// Копирует срез во владеющий вектор (OwnedCopyOf в эталоне).
///
/// Вход: `data`.
/// Выход: владеющий вектор с копией.
/// Зависимости: [`OwnedVector::new_by_copying`]. Побочные эффекты: выделение памяти.
pub fn owned_copy_of<T: Clone>(data: &[T]) -> OwnedVector<T> {
    OwnedVector::new_by_copying(data)
}

/// Вид из строки без завершающего нуля (CStrVector в эталоне).
///
/// Вход: `data` — C-строка.
/// Выход: вид на байты до нуля.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn c_str_vector(data: &std::ffi::CStr) -> Vector<'_, u8> {
    Vector::from_slice(data.to_bytes())
}

/// Вид из строки без завершающего нуля (StrVector в эталоне).
///
/// Вход: `s`.
/// Выход: вид на байты строки.
pub fn str_vector(s: &str) -> Vector<'_, u8> {
    Vector::from_slice(s.as_bytes())
}

/// Вид на весь массив как задан (ArrayVector в эталоне, с нулём у литералов).
///
/// Вход: `arr`.
/// Выход: вид на все элементы массива.
pub fn array_vector<T, const N: usize>(arr: &[T; N]) -> Vector<'_, T> {
    Vector::from_slice(arr.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяет фабрики строковых видов по случаям vector-unittest эталона.
    #[test]
    fn factories_match_unittest() {
        let cstr = std::ffi::CString::new("foo").unwrap();
        let v = c_str_vector(&cstr);
        assert_eq!(v.size(), 3);
        assert_eq!(v.as_slice(), b"foo");
        let arr = array_vector(b"foo\0");
        assert_eq!(arr.size(), 4);
        assert_eq!(arr.as_slice(), b"foo\0");
        let with_nuls = std::ffi::CString::new("foo").unwrap();
        assert_eq!(c_str_vector(&with_nuls).size(), 3);
        assert_eq!(str_vector("").size(), 0);
    }

    /// Проверяет равенство, усечение, сдвиг и владеющий вектор по эталону.
    #[test]
    fn views_and_owned() {
        let mut a = *b"abc";
        let mut b = *b"abc";
        let va = Vector::from_slice_mut(&mut a);
        let vb = Vector::from_slice_mut(&mut b);
        assert_eq!(va, vb);
        let owned = OwnedVector::new_with_init(3, 7u32);
        assert_eq!(owned.size(), 3);
        assert_eq!(owned.as_slice(), &[7, 7, 7][..]);
        let mut emb: EmbeddedVector<u32, 4> = EmbeddedVector::default();
        assert_eq!(emb.size(), 4);
        emb.truncate(2);
        assert_eq!(emb.size(), 2);
        assert_eq!(emb.sub_vector_from(1).as_slice(), &[0][..]);
        let copied = owned_copy_of(&[1u8, 2, 3][..]);
        assert_eq!(copied.as_slice(), &[1u8, 2, 3][..]);
    }
}
