# Native observer model / Нативный наблюдатель

## English

The live Rust VM delegates the observer's wrapping 32-bit fingerprint to
`ObserverFingerprint.ys` and the one-step pulse decision to
`ObserverTransition.ys`. Both are shared-target scalar records. The Rust host
continues to classify structural blocks, resolve the watched neighbor, keep
the full 64-bit tick and store the existing `Cell.watched: u32`. The two
32-bit code halves and the signed fingerprint preserve every original bit.
The first tick cannot pulse; a changed fingerprint during an active pulse
is still remembered, without retriggering. The JVM staged component system
uses both shared records with a zero high word for its 32-bit block codes.
Structural classification remains in each host.

Previous native verification: 327,680 deterministic word/power combinations,
2,560 actual Cell fingerprints and 12,800 transitions (all host power bytes, initialization
and equal/different high-bit fingerprints), plus live VM sequences and the
existing observer wire and snapshot regressions. The full host suite:
195 passed in Debug and Release, 72 ignored game/external tests.

Shared-target verification on compiler 0.2.1 / JDK 21: 16,768 exact
wrapped word/power fingerprints, 17 independent native/JVM circuits,
432 sequential ticks and 556,416 matching state fields. The native
fixture hash remains unchanged. This is not a game integration test.

On Rust 1.100 x86-64 -O, the exact old and new fingerprint adapters compile
to one function. The pulse fragments have the same instruction sequence,
with equality comparison operands reversed. No additional call or heap
allocation is introduced. This is not a whole-VM or FPS speedup claim.

Reproduce after generating the native models:
`bash tools/bench/observer-signal.sh` (baseline `4e97949`).

## Русский

Рабочий Rust VM делегирует точный 32-битный отпечаток наблюдаемой клетки
`ObserverFingerprint.ys`, а решение о коротком импульсе —
`ObserverTransition.ys`. Обе записи имеют цель `shared`.
Хост по-прежнему классифицирует структурные блоки, находит соседнюю клетку,
сохраняет полный 64-битный тик и прежнее поле `Cell.watched: u32`.
Знаковое представление не меняет ни одного бита отпечатка; первый шаг
не создаёт импульс, изменение во время активного импульса запоминается,
но не вызывает повторного импульса. Стадийная JVM-система использует те же
две записи с нулевым старшим словом 32-битного кода блока. Классификация
структурных блоков остаётся в каждом хосте.

Предыдущая нативная проверка: 327 680 сочетаний слова и мощности,
2 560 отпечатков реальных `Cell` и 12 800 переходов, включая все байтовые мощности и старший бит,
а также реальная последовательность VM и прежние регрессии. 195 host-тестов
пройдены в Debug и Release, 72 игровых/внешних пропущены.

Проверка общей цели на компиляторе 0.2.1 и JDK 21: 16 768 точных
отпечатков слов и мощности, 17 независимых нативных/JVM-схем,
432 последовательных тика и 556 416 совпавших полей состояния. Хеш
нативной fixture не изменился. Это не проверка интеграции с игрой.

Rust 1.100 x86-64 -O объединяет прежний и новый адаптер отпечатка в одну
функцию, а импульс получает ту же последовательность инструкций с
переставленными операндами сравнения на равенство. Дополнительного внешнего
вызова или выделения памяти нет. Это не заявление об ускорении всего VM или FPS.
Скрипт воспроизведения приведён выше.
