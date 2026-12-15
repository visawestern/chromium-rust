//! Спайк Д (v2.3.5): порт SVGTransform из Blink R0 и его JS-обёртка.
//!
//! Портируются `SVGTransform` (значение из svg_transform.h/.cc) и
//! `SVGTransformTearOff` (svg_transform_tear_off.h/.cc) с сохранением
//! семантики сеттеров и матрицы AffineTransform (double, как в эталоне).
//! Связка со сценариями — сгенерированный генератором спайка В trait.

pub mod bindings;

use bindings::svg_transform::SVGTransform as BindingsTrait;

/// Ошибка WebIDL для сгенерированных связок (аналог ExceptionState в Blink).
#[derive(Debug, Clone, PartialEq)]
pub struct IdlError {
    /// Сообщение об ошибке.
    pub message: String,
}

/// Значение SVGMatrix из svg_matrix.idl: шесть double-компонентов.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SVGMatrix {
    /// Компонент a.
    pub a: f64,
    /// Компонент b.
    pub b: f64,
    /// Компонент c.
    pub c: f64,
    /// Компонент d.
    pub d: f64,
    /// Компонент e.
    pub e: f64,
    /// Компонент f.
    pub f: f64,
}

/// Аффинное преобразование Blink (double, строки матрицы [a c e; b d f]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AffineTransform {
    /// Компонент a.
    pub a: f64,
    /// Компонент b.
    pub b: f64,
    /// Компонент c.
    pub c: f64,
    /// Компонент d.
    pub d: f64,
    /// Компонент e.
    pub e: f64,
    /// Компонент f.
    pub f: f64,
}

impl Default for AffineTransform {
    /// Единичная матрица, как умолчание AffineTransform в Blink.
    fn default() -> Self {
        AffineTransform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 }
    }
}

impl AffineTransform {
    /// Делает матрицу единичной.
    ///
    /// Вход: нет.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет матрицу.
    pub fn make_identity(&mut self) {
        *self = AffineTransform::default();
    }

    /// Домножает преобразование переноса справа (как Blink AffineTransform).
    ///
    /// Вход: `tx`; `ty`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет матрицу.
    pub fn translate(&mut self, tx: f64, ty: f64) {
        self.e += self.a * tx + self.c * ty;
        self.f += self.b * tx + self.d * ty;
    }

    /// Домножает поворот на угол в градусах справа.
    ///
    /// Вход: `angle_degrees`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет матрицу.
    pub fn rotate(&mut self, angle_degrees: f64) {
        let rad = angle_degrees.to_radians();
        let (sin, cos) = rad.sin_cos();
        let (a, b, c, d) = (self.a, self.b, self.c, self.d);
        self.a = a * cos + c * sin;
        self.b = b * cos + d * sin;
        self.c = c * cos - a * sin;
        self.d = d * cos - b * sin;
    }

    /// Домножает наклон по X на угол в градусах справа.
    ///
    /// Вход: `angle_degrees`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет матрицу.
    pub fn skew_x(&mut self, angle_degrees: f64) {
        let tan = angle_degrees.to_radians().tan();
        let (a, b, c, d) = (self.a, self.b, self.c, self.d);
        self.c += a * tan;
        self.d += b * tan;
    }

    /// Домножает наклон по Y на угол в градусах справа.
    ///
    /// Вход: `angle_degrees`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет матрицу.
    pub fn skew_y(&mut self, angle_degrees: f64) {
        let tan = angle_degrees.to_radians().tan();
        let (a, b, c, d) = (self.a, self.b, self.c, self.d);
        self.a += c * tan;
        self.b += d * tan;
    }

    /// Домножает неп-uniformное масштабирование справа.
    ///
    /// Вход: `sx`; `sy`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет матрицу.
    pub fn scale_non_uniform(&mut self, sx: f64, sy: f64) {
        self.a *= sx;
        self.b *= sx;
        self.c *= sy;
        self.d *= sy;
    }

    /// Применяет преобразование к точке.
    ///
    /// Вход: `x`; `y`.
    /// Выход: преобразованная точка.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }

    /// Собирает SVGMatrix из компонентов.
    ///
    /// Вход: нет.
    /// Выход: значение SVGMatrix.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn to_svg_matrix(&self) -> SVGMatrix {
        SVGMatrix { a: self.a, b: self.b, c: self.c, d: self.d, e: self.e, f: self.f }
    }

    /// Собирает аффинное преобразование из SVGMatrix.
    ///
    /// Вход: `m`.
    /// Выход: значение AffineTransform.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn from_svg_matrix(m: &SVGMatrix) -> Self {
        AffineTransform { a: m.a, b: m.b, c: m.c, d: m.d, e: m.e, f: m.f }
    }
}

/// Тип преобразования SVGTransform (значения из svg_transform.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum SvgTransformType {
    /// Неизвестное.
    Unknown = 0,
    /// Матрица.
    Matrix = 1,
    /// Перенос.
    Translate = 2,
    /// Масштаб.
    Scale = 3,
    /// Поворот.
    Rotate = 4,
    /// Наклон по X.
    SkewX = 5,
    /// Наклон по Y.
    SkewY = 6,
}

/// Значение SVGTransform: тип, угол, центр поворота и матрица.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgTransform {
    transform_type: SvgTransformType,
    angle: f32,
    center: (f32, f32),
    matrix: AffineTransform,
}

impl Default for SvgTransform {
    /// Неизвестный тип с единичной матрицей, как конструктор по умолчанию в Blink.
    fn default() -> Self {
        SvgTransform {
            transform_type: SvgTransformType::Unknown,
            angle: 0.0,
            center: (0.0, 0.0),
            matrix: AffineTransform::default(),
        }
    }
}

impl SvgTransform {
    /// Создаёт значение с типом матрицы и единичной матрицей (CreateDetached).
    ///
    /// Вход: нет.
    /// Выход: значение типа Matrix.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn detached() -> Self {
        SvgTransform {
            transform_type: SvgTransformType::Matrix,
            ..SvgTransform::default()
        }
    }

    /// Тип преобразования.
    ///
    /// Вход: нет.
    /// Выход: тип.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn transform_type(&self) -> SvgTransformType {
        self.transform_type
    }

    /// Матрица преобразования.
    ///
    /// Вход: нет.
    /// Выход: ссылка на матрицу.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn matrix(&self) -> &AffineTransform {
        &self.matrix
    }

    /// Угол для rotate/skew.
    ///
    /// Вход: нет.
    /// Выход: угол в градусах.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn angle(&self) -> f32 {
        self.angle
    }

    /// Центр поворота.
    ///
    /// Вход: нет.
    /// Выход: пара координат.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn center(&self) -> (f32, f32) {
        self.center
    }

    /// Устанавливает матрицу: тип Matrix, угол сброшен в 0 (как Blink).
    ///
    /// Вход: `matrix`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет значение.
    pub fn set_matrix(&mut self, matrix: AffineTransform) {
        self.transform_type = SvgTransformType::Matrix;
        self.angle = 0.0;
        self.matrix = matrix;
    }

    /// Устанавливает перенос.
    ///
    /// Вход: `tx`; `ty`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет значение.
    pub fn set_translate(&mut self, tx: f32, ty: f32) {
        self.transform_type = SvgTransformType::Translate;
        self.angle = 0.0;
        self.matrix.make_identity();
        self.matrix.translate(f64::from(tx), f64::from(ty));
    }

    /// Устанавливает масштаб.
    ///
    /// Вход: `sx`; `sy`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет значение.
    pub fn set_scale(&mut self, sx: f32, sy: f32) {
        self.transform_type = SvgTransformType::Scale;
        self.angle = 0.0;
        self.center = (0.0, 0.0);
        self.matrix.make_identity();
        self.matrix.scale_non_uniform(f64::from(sx), f64::from(sy));
    }

    /// Устанавливает поворот вокруг центра.
    ///
    /// Вход: `angle` в градусах; `cx`; `cy`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет значение.
    pub fn set_rotate(&mut self, angle: f32, cx: f32, cy: f32) {
        self.transform_type = SvgTransformType::Rotate;
        self.angle = angle;
        self.center = (cx, cy);
        self.matrix.make_identity();
        self.matrix.translate(f64::from(cx), f64::from(cy));
        self.matrix.rotate(f64::from(angle));
        self.matrix.translate(f64::from(-cx), f64::from(-cy));
    }

    /// Устанавливает наклон по X.
    ///
    /// Вход: `angle` в градусах.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет значение.
    pub fn set_skew_x(&mut self, angle: f32) {
        self.transform_type = SvgTransformType::SkewX;
        self.angle = angle;
        self.matrix.make_identity();
        self.matrix.skew_x(f64::from(angle));
    }

    /// Устанавливает наклон по Y.
    ///
    /// Вход: `angle` в градусах.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: изменяет значение.
    pub fn set_skew_y(&mut self, angle: f32) {
        self.transform_type = SvgTransformType::SkewY;
        self.angle = angle;
        self.matrix.make_identity();
        self.matrix.skew_y(f64::from(angle));
    }
}

/// JS-обёртка значения: владеет значением и флагом неизменяемости animVal.
pub struct SvgTransformTearOff {
    target: SvgTransform,
    immutable: bool,
}

impl SvgTransformTearOff {
    /// Создаёт отдельную изменяемую обёртку как CreateDetached в Blink.
    ///
    /// Вход: нет.
    /// Выход: обёртка с матрицей-единицей.
    /// Зависимости: [`SvgTransform::detached`]. Побочные эффекты: нет.
    pub fn create_detached() -> Self {
        SvgTransformTearOff { target: SvgTransform::detached(), immutable: false }
    }

    /// Создаёт неизменяемую обёртку поверх значения (привязка к animVal).
    ///
    /// Вход: `value`.
    /// Выход: обёртка с флагом immutable.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn bind_immutable(value: SvgTransform) -> Self {
        SvgTransformTearOff { target: value, immutable: true }
    }

    /// Значение под обёрткой.
    ///
    /// Вход: нет.
    /// Выход: ссылка на значение.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn target(&self) -> &SvgTransform {
        &self.target
    }

    /// Проверяет изменяемость перед сеттером.
    ///
    /// Вход: нет.
    /// Выход: ошибка только для чтения при immutable.
    /// Зависимости: нет. Побочные эффекты: нет.
    fn check_mutable(&self) -> Result<(), IdlError> {
        if self.immutable {
            Err(IdlError { message: "только для чтения".into() })
        } else {
            Ok(())
        }
    }
}

impl BindingsTrait for SvgTransformTearOff {
    /// Тип преобразования числовым значением IDL-констант.
    fn type_(&self) -> u16 {
        self.target.transform_type() as u16
    }

    /// Матрица текущим значением (идентичность возвращаемого объекта —
    /// упрощение спайка: в Blink объект матрицы кэшируется).
    fn matrix(&self) -> SVGMatrix {
        self.target.matrix().to_svg_matrix()
    }

    /// Угол текущего преобразования.
    fn angle(&self) -> f32 {
        self.target.angle()
    }

    /// Устанавливает матрицу из SVGMatrix.
    fn set_matrix(&mut self, matrix: SVGMatrix) -> Result<(), IdlError> {
        self.check_mutable()?;
        self.target.set_matrix(AffineTransform::from_svg_matrix(&matrix));
        Ok(())
    }

    /// Устанавливает перенос.
    fn set_translate(&mut self, tx: f32, ty: f32) -> Result<(), IdlError> {
        self.check_mutable()?;
        self.target.set_translate(tx, ty);
        Ok(())
    }

    /// Устанавливает масштаб.
    fn set_scale(&mut self, sx: f32, sy: f32) -> Result<(), IdlError> {
        self.check_mutable()?;
        self.target.set_scale(sx, sy);
        Ok(())
    }

    /// Устанавливает поворот вокруг центра.
    fn set_rotate(&mut self, angle: f32, cx: f32, cy: f32) -> Result<(), IdlError> {
        self.check_mutable()?;
        self.target.set_rotate(angle, cx, cy);
        Ok(())
    }

    /// Устанавливает наклон по X.
    fn set_skew_x(&mut self, angle: f32) -> Result<(), IdlError> {
        self.check_mutable()?;
        self.target.set_skew_x(angle);
        Ok(())
    }

    /// Устанавливает наклон по Y.
    fn set_skew_y(&mut self, angle: f32) -> Result<(), IdlError> {
        self.check_mutable()?;
        self.target.set_skew_y(angle);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Проверяет создание, изменение состояния, ошибочное обращение,
    /// завершение жизни и повторное создание (3.5.7–3.5.11).
    #[test]
    fn tearoff_lifecycle() {
        let mut tear = SvgTransformTearOff::create_detached();
        assert_eq!(BindingsTrait::type_(&tear), 1);
        BindingsTrait::set_translate(&mut tear, 5.0, 7.0).unwrap();
        assert_eq!(BindingsTrait::type_(&tear), 2);
        let m = BindingsTrait::matrix(&tear);
        assert_eq!((m.e, m.f), (5.0, 7.0));
        BindingsTrait::set_rotate(&mut tear, 90.0, 10.0, 10.0).unwrap();
        let rotated = tear.target().matrix().apply(10.0, 10.0);
        assert!((rotated.0 - 10.0).abs() < 1e-9 && (rotated.1 - 10.0).abs() < 1e-9);
        let mut immutable = SvgTransformTearOff::bind_immutable(SvgTransform::default());
        assert!(BindingsTrait::set_translate(&mut immutable, 1.0, 1.0).is_err());
        drop(immutable);
        let mut recreated = SvgTransformTearOff::create_detached();
        assert_eq!(BindingsTrait::type_(&recreated), 1);
        BindingsTrait::set_skew_x(&mut recreated, 45.0).unwrap();
        let skewed = BindingsTrait::matrix(&recreated);
        assert!((skewed.c - 1.0).abs() < 1e-9);
    }
}
