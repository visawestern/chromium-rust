# Chromium-Rust

Полный самостоятельный перенос открытого Chromium на Rust: собственные V8 и Blink, оболочка на GPUI, библиотечное ядро и внешнее управление.

## Документы

- [Техническое задание](docs/техническое-задание.md) — утверждённая редакция v2.
- [План работ](docs/план-работ.md) — этапы v2.0–v2.11 с атомарными пунктами.
- [Правила кодинга](docs/правила-кодинга.md) — обязательные правила качества.
- [Паспорт эталона R0](docs/эталон-R0.md) и [прогресс](docs/прогресс.md).

## Сборка и проверки

Компилятор закреплён файлом `rust-toolchain.toml` (1.100.1).

```
cargo build --workspace                                  # сборка
cargo test -p xtask                                      # проверки инструмента
cargo clippy -p xtask --all-targets -- -D warnings        # линтер без предупреждений
cargo run -p xtask -- test xtask                          # проверки части через запускатель
cargo run -p xtask -- compare --expected e.tsv --actual a.tsv
cargo run -p xtask -- check-clean-rebuild                 # чистая повторная сборка
```
