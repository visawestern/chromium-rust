//! Сгенерировано генератором спайка В из svg_transform.idl; не править вручную.

// ImplementedAs: SVGTransformTearOff
pub trait SVGTransform {
    const SVG_TRANSFORM_UNKNOWN: u16 = 0;
    const SVG_TRANSFORM_MATRIX: u16 = 1;
    const SVG_TRANSFORM_TRANSLATE: u16 = 2;
    const SVG_TRANSFORM_SCALE: u16 = 3;
    const SVG_TRANSFORM_ROTATE: u16 = 4;
    const SVG_TRANSFORM_SKEWX: u16 = 5;
    const SVG_TRANSFORM_SKEWY: u16 = 6;
    /// Геттер атрибута type.
    fn type_(&self) -> u16;
    /// Геттер атрибута matrix.
    fn matrix(&self) -> crate::SVGMatrix;
    /// Геттер атрибута angle.
    fn angle(&self) -> f32;
    /// Метод setMatrix из описания WebIDL.
    fn set_matrix(&mut self, matrix: crate::SVGMatrix) -> Result<(), crate::IdlError>;
    /// Метод setTranslate из описания WebIDL.
    fn set_translate(&mut self, tx: f32, ty: f32) -> Result<(), crate::IdlError>;
    /// Метод setScale из описания WebIDL.
    fn set_scale(&mut self, sx: f32, sy: f32) -> Result<(), crate::IdlError>;
    /// Метод setRotate из описания WebIDL.
    fn set_rotate(&mut self, angle: f32, cx: f32, cy: f32) -> Result<(), crate::IdlError>;
    /// Метод setSkewX из описания WebIDL.
    fn set_skew_x(&mut self, angle: f32) -> Result<(), crate::IdlError>;
    /// Метод setSkewY из описания WebIDL.
    fn set_skew_y(&mut self, angle: f32) -> Result<(), crate::IdlError>;
}

