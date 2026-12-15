//! Порт `v8/src/base/ieee754.h` и `ieee754.cc` эталона R0 (адаптация fdlibm).
//!
//! Соответствие: делегированные в эталоне функции (`LIBC_NAMESPACE::shared::*`
//! и `std::tanh`) выражаются методами `f64` стандартной библиотеки Rust —
//! та же делегация в платформенный libm; собственные формулы эталона
//! (acosh, asinh, atanh, cosh, sinh) перенесены дословно по веткам и
//! константам, включая возвраты x+x для Inf/NaN и huge*huge при переполнении.
//! Сигнализирующий NaN оригинала представлен битами 0x7FF0…0001.

/// Сигнализирующий NaN как в эталоне (`signaling_NaN`).
const SIGNALING_NAN_BITS: u64 = 0x7ff0_0000_0000_0001;
/// ln(2) из fdlibm (0x3FE62E42, 0xFEFA39EF) — те же биты, что у LN_2 std.
const LN2: f64 = std::f64::consts::LN_2;

/// Старшее слово double как в GET_HIGH_WORD эталона.
///
/// Вход: `x`.
/// Выход: старшие 32 бита со знаком.
/// Зависимости: нет. Побочные эффекты: нет.
fn high_word(x: f64) -> i32 {
    (x.to_bits() >> 32) as i32
}

/// Младшее слово double как в EXTRACT_WORDS эталона.
///
/// Вход: `x`.
/// Выход: младшие 32 бита.
/// Зависимости: нет. Побочные эффекты: нет.
fn low_word(x: f64) -> u32 {
    x.to_bits() as u32
}

/// Arc cosine (делегация shared::acos в эталоне).
pub fn acos(x: f64) -> f64 {
    x.acos()
}

/// Arc sine (делегация shared::asin в эталоне).
pub fn asin(x: f64) -> f64 {
    x.asin()
}

/// Principal arc tangent (делегация shared::atan в эталоне).
pub fn atan(x: f64) -> f64 {
    x.atan()
}

/// Arc tangent по квадранту (делегация shared::atan2 в эталоне).
pub fn atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}

/// Cosine (делегация shared::cos в эталоне).
pub fn cos(x: f64) -> f64 {
    x.cos()
}

/// Sine (делегация shared::sin в эталоне).
pub fn sin(x: f64) -> f64 {
    x.sin()
}

/// Tangent (делегация shared::tan в эталоне).
pub fn tan(x: f64) -> f64 {
    x.tan()
}

/// Hyperbolic tangent (std::tanh в эталоне).
pub fn tanh(x: f64) -> f64 {
    x.tanh()
}

/// Base-e exponential (делегация shared::exp в эталоне).
pub fn exp(x: f64) -> f64 {
    x.exp()
}

/// Exponential minus one (делегация shared::expm1 в эталоне).
pub fn expm1(x: f64) -> f64 {
    x.exp_m1()
}

/// Natural logarithm (делегация shared::log в эталоне).
pub fn log(x: f64) -> f64 {
    x.ln()
}

/// log(1+x) точно у нуля (делегация shared::log1p в эталоне).
pub fn log1p(x: f64) -> f64 {
    x.ln_1p()
}

/// Base-2 logarithm (делегация shared::log2 в эталоне).
pub fn log2(x: f64) -> f64 {
    x.log2()
}

/// Base-10 logarithm (делегация shared::log10 в эталоне).
pub fn log10(x: f64) -> f64 {
    x.log10()
}

/// Cube root (делегация shared::cbrt в эталоне).
pub fn cbrt(x: f64) -> f64 {
    x.cbrt()
}

/// Историческое поведение pow (legacy в эталоне делегирует в shared::pow).
pub fn legacy_pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}

/// Namespace legacy эталона с исторической семантикой pow.
pub mod legacy {
    /// Возводит в степень x^y (shared::pow в эталоне).
    pub fn pow(x: f64, y: f64) -> f64 {
        x.powf(y)
    }
}

/// Inverse hyperbolic cosine по fdlibm-формуле эталона.
///
/// Вход: `x`; при x<1 возвращается сигнализирующий NaN.
/// Выход: значение acosh(x) с ветками по старшему слову как в оригинале.
/// Зависимости: [`log`], [`log1p`]. Побочные эффекты: нет.
pub fn acosh(x: f64) -> f64 {
    let hx = high_word(x);
    let lx = low_word(x);
    if hx < 0x3ff0_0000 {
        f64::from_bits(SIGNALING_NAN_BITS)
    } else if hx >= 0x41b0_0000 {
        if hx >= 0x7ff0_0000 {
            x + x
        } else {
            log(x) + LN2
        }
    } else if (hx.wrapping_sub(0x3ff0_0000) | lx as i32) == 0 {
        0.0
    } else if hx > 0x4000_0000 {
        let t = x * x;
        log(2.0 * x - 1.0 / (x + (t - 1.0).sqrt()))
    } else {
        let t = x - 1.0;
        log1p(t + (2.0 * t + t * t).sqrt())
    }
}

/// Inverse hyperbolic sine по fdlibm-формуле эталона.
///
/// Вход: `x`.
/// Выход: значение asinh(x) со знаком x.
/// Зависимости: [`log`], [`log1p`]. Побочные эффекты: нет.
pub fn asinh(x: f64) -> f64 {
    let hx = high_word(x);
    let ix = hx & 0x7fff_ffff;
    if ix >= 0x7ff0_0000 {
        return x + x;
    }
    if ix < 0x3e30_0000 && 1.0e300 + x > 1.0 {
        return x;
    }
    let w = if ix > 0x41b0_0000 {
        log(x.abs()) + LN2
    } else if ix > 0x4000_0000 {
        let t = x.abs();
        log(2.0 * t + 1.0 / ((x * x + 1.0).sqrt() + t))
    } else {
        let t = x * x;
        log1p(x.abs() + t / (1.0 + (1.0 + t).sqrt()))
    };
    if hx > 0 {
        w
    } else {
        -w
    }
}

/// Inverse hyperbolic tangent по fdlibm-формуле эталона.
///
/// Вход: `x`; при |x|>1 сигнализирующий NaN, при |x|=1 бесконечность со знаком.
/// Выход: значение atanh(x).
/// Зависимости: [`log1p`]. Побочные эффекты: нет.
pub fn atanh(x: f64) -> f64 {
    let hx = high_word(x);
    let lx = low_word(x);
    let ix = hx & 0x7fff_ffff;
    // Исходное выражение эталона с NegateWithWraparound эквивалентно
    // проверке |x| > 1 по старшему слову и ненулевому младшему.
    if ix > 0x3ff0_0000 || (ix == 0x3ff0_0000 && lx != 0) {
        return f64::from_bits(SIGNALING_NAN_BITS);
    }
    if ix == 0x3ff0_0000 {
        return if x > 0.0 { f64::INFINITY } else { f64::NEG_INFINITY };
    }
    if ix < 0x3e30_0000 && 1.0e300 + x > 0.0 {
        return x;
    }
    let ax = f64::from_bits(((ix as u32 as u64) << 32) | u64::from(lx));
    let t = if ix < 0x3fe0_0000 {
        let t = ax + ax;
        0.5 * log1p(t + t * ax / (1.0 - ax))
    } else {
        0.5 * log1p((ax + ax) / (1.0 - ax))
    };
    if hx >= 0 {
        t
    } else {
        -t
    }
}

/// Hyperbolic cosine по ES6-формуле эталона с ветками по старшему слову.
///
/// Вход: `x`.
/// Выход: значение cosh(x); Inf и NaN дают x*x, переполнение — huge*huge.
/// Зависимости: [`exp`], [`expm1`]. Побочные эффекты: нет.
pub fn cosh(x: f64) -> f64 {
    const KCOSH_OVERFLOW: f64 = 710.4758600739439;
    const HUGE: f64 = 1.0e300;
    let ix = high_word(x) & 0x7fff_ffff;
    let ax = x.abs();
    if ix < 0x3fd6_2e43 {
        let t = expm1(ax);
        let w = 1.0 + t;
        if ix < 0x3c80_0000 {
            return w;
        }
        return 1.0 + (t * t) / (w + w);
    }
    if ix < 0x4036_0000 {
        let t = exp(ax);
        return 0.5 * t + 0.5 / t;
    }
    if ix < 0x4086_2e42 {
        return 0.5 * exp(ax);
    }
    if ax <= KCOSH_OVERFLOW {
        let w = exp(0.5 * ax);
        let t = 0.5 * w;
        return t * w;
    }
    if ix >= 0x7ff0_0000 {
        return x * x;
    }
    HUGE * HUGE
}

/// Hyperbolic sine по ES6-формуле эталона.
///
/// Вход: `x`.
/// Выход: значение sinh(x) со знаком x; переполнение — x*shuge.
/// Зависимости: [`exp`], [`expm1`]. Побочные эффекты: нет.
pub fn sinh(x: f64) -> f64 {
    const KSINH_OVERFLOW: f64 = 710.4758600739439;
    const TWO_M28: f64 = 3.725290298461914e-9;
    const LOG_MAXD: f64 = 709.7822265625;
    const SHUGE: f64 = 1.0e307;
    let h = if x < 0.0 { -0.5 } else { 0.5 };
    let ax = x.abs();
    if ax < 22.0 {
        if ax < TWO_M28 {
            return x;
        }
        let t = expm1(ax);
        if ax < 1.0 {
            return h * (2.0 * t - t * t / (t + 1.0));
        }
        return h * (t + t / (t + 1.0));
    }
    if ax < LOG_MAXD {
        return h * exp(ax);
    }
    if ax <= KSINH_OVERFLOW {
        let w = exp(0.5 * ax);
        let t = h * w;
        return t * w;
    }
    x * SHUGE
}

#[cfg(test)]
mod tests {
    use super::super::ieee754::{acosh, asin, asinh, atan, atanh, cosh, exp, log, sinh};

    /// Проверяет собственные fdlibm-формулы на известных значениях и границах веток.
    #[test]
    fn custom_formulas() {
        assert_eq!(acosh(1.0), 0.0);
        assert!(acosh(0.5).is_nan());
        assert!(acosh(2.0) - 1.316_957_896_924_816_6 < 1e-12);
        assert_eq!(asinh(0.0), 0.0);
        assert!(asinh(1.0) - 0.881_373_587_019_543 < 1e-12);
        assert!(asinh(-1.0) + 0.881_373_587_019_543 < 1e-12);
        assert_eq!(atanh(0.0), 0.0);
        assert_eq!(atanh(1.0), f64::INFINITY);
        assert_eq!(atanh(-1.0), f64::NEG_INFINITY);
        assert!(atanh(2.0).is_nan());
        assert!(atanh(0.5) - 0.549_306_144_334_054_9 < 1e-12);
        assert_eq!(cosh(0.0), 1.0);
        assert!(cosh(1.0) - 1.543_080_634_815_243_7 < 1e-12);
        assert_eq!(cosh(f64::INFINITY), f64::INFINITY);
        assert_eq!(sinh(0.0), 0.0);
        assert!(sinh(1.0) - 1.175_201_193_643_801_4 < 1e-12);
        assert!(sinh(-1.0) + 1.175_201_193_643_801_4 < 1e-12);
        assert_eq!(sinh(f64::INFINITY), f64::INFINITY);
        assert!(sinh(800.0).is_infinite());
    }

    /// Проверяет делегированные в системный libm функции на особых точках.
    #[test]
    fn delegated_special_points() {
        assert_eq!(super::super::ieee754::acos(1.0), 0.0);
        assert_eq!(asin(0.0), 0.0);
        assert_eq!(atan(0.0), 0.0);
        assert!(exp(1.0) - std::f64::consts::E < 1e-15);
        assert!((log(std::f64::consts::E) - 1.0).abs() < 1e-15);
        assert_eq!(super::super::ieee754::legacy_pow(2.0, 10.0), 1024.0);
        assert_eq!(super::super::ieee754::atan2(1.0, 0.0), std::f64::consts::FRAC_PI_2);
    }
}
